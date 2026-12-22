use std::{
    fmt::{Debug, Formatter},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use eyre::bail;
use psp_client_executor::io::{ClientExecutorInput, CommittedResult};
use sp1_sdk::{Elf, ProveRequest, Prover, ProvingKey, SP1ProofMode, SP1Stdin, SP1VerifyingKey};
use tracing::{info, warn, Instrument};

use crate::{Config, ExecutionHooks, ExecutorComponents, HostExecutor};

pub async fn build_executor<C>(
    elf: Vec<u8>,
    client: Arc<C::Prover>,
    hooks: C::Hooks,
    config: Config,
) -> eyre::Result<FullExecutor<C>>
where
    C: ExecutorComponents,
{
    FullExecutor::try_new(elf, client, hooks, config).await
}

pub trait ProgramExecutor<C: ExecutorComponents> {
    #[allow(async_fn_in_trait)]
    async fn execute(&self, filename: &str) -> eyre::Result<()>;

    fn client(&self) -> Arc<C::Prover>;

    fn pk(&self) -> Arc<<C::Prover as Prover>::ProvingKey>;

    fn vk(&self) -> Arc<SP1VerifyingKey>;

    fn config(&self) -> &Config;

    /// Serialize a client input into zkVM stdin.
    fn build_stdin(&self, client_input: &ClientExecutorInput) -> eyre::Result<SP1Stdin> {
        let mut stdin = SP1Stdin::new();
        stdin.write_vec(bincode::serialize(client_input)?);
        Ok(stdin)
    }

    /// If `stdin_dir` is configured, persist a program's zkVM stdin (bincode).
    fn save_stdin(&self, filename: &str, stdin: &SP1Stdin) -> eyre::Result<()> {
        let Some(dir) = self.config().stdin_dir.as_ref() else { return Ok(()) };

        std::fs::create_dir_all(dir)?;
        let filename = Path::new(filename)
            .file_name()
            .ok_or_else(|| eyre::eyre!("Invalid filename: {filename}"))?;
        let path = dir.join(filename).with_extension("bin");
        let mut file = std::fs::File::create(&path)?;
        bincode::serialize_into(&mut file, stdin)?;

        info!("Saved stdin to {}", path.display());
        Ok(())
    }

    /// Execute the program in the zkVM to validate it, firing `on_execution_end` with the
    /// measured execution duration.
    ///
    /// Returns the cycle count from the execution report. This is the only source of the cycle
    /// count: the local prover does not expose it from `prove` in SP1 v6.
    ///
    /// The execution runs on a dedicated task, so when the caller drives this concurrently with
    /// proving (see the ethproofs pipeline) the execution runs in parallel with the prover.
    #[allow(async_fn_in_trait)]
    async fn execute_input(
        &self,
        client_input: &ClientExecutorInput,
        stdin: SP1Stdin,
        hooks: &C::Hooks,
    ) -> eyre::Result<u64> {
        let elf = self.pk().elf().clone();
        let client = self.client();
        let execution_start = Instant::now();

        let (mut public_values, execution_report) =
            tokio::spawn(async move { client.execute(elf, stdin).await }.in_current_span())
                .await
                .map_err(|err| eyre::eyre!("execution task failed: {err}"))?
                .map_err(|err| eyre::eyre!("{err}"))?;
        let execution_duration = execution_start.elapsed();

        let result = public_values.read::<CommittedResult>();

        if result.source != *client_input {
            bail!("Source mismatch");
        }

        info!(duration = ?execution_duration, "Execution successful");

        hooks.on_execution_end(&result, &execution_report, execution_duration).await?;

        Ok(execution_report.total_instruction_count())
    }

    /// Generate a proof for a prepared stdin, firing `on_proving_start` and returning the
    /// serialized proof together with how long proving took.
    ///
    /// This does not fire `on_proving_end` — the caller does, once it also has the cycle count
    /// (which comes from execution). Splitting it out lets execution and proving run
    /// concurrently: proving does not depend on the validation-execute, and they use different
    /// resources (GPU vs CPU).
    #[allow(async_fn_in_trait)]
    async fn prove_only(
        &self,
        client_input: &ClientExecutorInput,
        stdin: SP1Stdin,
        prove_mode: SP1ProofMode,
        hooks: &C::Hooks,
    ) -> eyre::Result<(Vec<u8>, Duration)> {
        info!("Starting proof generation");

        let proving_start = Instant::now();
        hooks.on_proving_start(client_input).await?;
        let client = self.client();
        let pk = self.pk();

        let proof = client
            .prove(pk.as_ref(), stdin)
            .mode(prove_mode)
            .await
            .map_err(|err| eyre::eyre!("{err}"))?;

        let proving_duration = proving_start.elapsed();
        let verification_start = Instant::now();
        client.verify(&proof, pk.verifying_key(), None)?;
        let verification_duration = verification_start.elapsed();

        let result = proof.public_values.clone().read::<CommittedResult>();

        if result.source != *client_input {
            bail!("Source mismatch");
        }

        hooks.on_proof_verified(&result, proving_duration, verification_duration)?;
        let proof_bytes = bincode::serialize(&proof)?;

        info!(duration = ?proving_duration, "Proof successfully generated!");

        Ok((proof_bytes, proving_duration))
    }

    #[allow(async_fn_in_trait)]
    async fn process_client(
        &self,
        filename: &str,
        client_input: ClientExecutorInput,
        hooks: &C::Hooks,
    ) -> eyre::Result<()> {
        let stdin = self.build_stdin(&client_input)?;
        self.save_stdin(filename, &stdin)?;

        match self.config().prove_mode {
            Some(prove_mode) => {
                let cycle_count = if self.config().skip_client_execution {
                    info!("Client execution skipped");
                    None
                } else {
                    Some(self.execute_input(&client_input, stdin.clone(), hooks).await?)
                };

                let (proof_bytes, proving_duration) =
                    self.prove_only(&client_input, stdin, prove_mode, hooks).await?;

                hooks
                    .on_proving_end(
                        &client_input,
                        &proof_bytes,
                        self.vk().as_ref(),
                        cycle_count,
                        proving_duration,
                    )
                    .await?;
            }
            None => {
                if self.config().skip_client_execution {
                    info!("Client execution skipped");
                } else {
                    self.execute_input(&client_input, stdin, hooks).await?;
                }
            }
        }

        Ok(())
    }

    /// Like [`Self::process_client`], but runs the validation-execute and proving
    /// *concurrently*: proving does not depend on the execute, and they use different resources
    /// (GPU vs CPU), so this keeps the execute off the proving critical path. Used by
    /// long-running proving services; the sequential
    /// [`Self::process_client`] is preferable for one-shot runs, where an execution failure
    /// should prevent spending GPU time on a doomed proof.
    ///
    /// Both sides are always run to completion even if the other fails, so a fast failure on
    /// one side still yields the other's metrics; every failure is surfaced rather than letting
    /// one error mask the other.
    #[allow(async_fn_in_trait)]
    async fn process_client_concurrent(
        &self,
        filename: &str,
        client_input: ClientExecutorInput,
        hooks: &C::Hooks,
    ) -> eyre::Result<()> {
        let stdin = self.build_stdin(&client_input)?;
        self.save_stdin(filename, &stdin)?;

        let Some(prove_mode) = self.config().prove_mode else {
            // Execute-only (proving disabled) — still runs for validation and metrics.
            if self.config().skip_client_execution {
                info!("Client execution skipped");
            } else {
                self.execute_input(&client_input, stdin, hooks).await?;
            }
            return Ok(());
        };

        if self.config().skip_client_execution {
            info!("Client execution skipped");
            let (proof_bytes, proving_duration) =
                self.prove_only(&client_input, stdin, prove_mode, hooks).await?;
            // Invariant: skipping execution while proving passes `cycle_count = None`, since the
            // count comes only from the execution report.
            hooks
                .on_proving_end(
                    &client_input,
                    &proof_bytes,
                    self.vk().as_ref(),
                    None,
                    proving_duration,
                )
                .await?;
            return Ok(());
        }

        let (execution, proof) = tokio::join!(
            self.execute_input(&client_input, stdin.clone(), hooks),
            self.prove_only(&client_input, stdin, prove_mode, hooks),
        );

        match (execution, proof) {
            (Ok(cycle_count), Ok((proof_bytes, proving_duration))) => {
                hooks
                    .on_proving_end(
                        &client_input,
                        &proof_bytes,
                        self.vk().as_ref(),
                        Some(cycle_count),
                        proving_duration,
                    )
                    .await?;

                Ok(())
            }
            // At least one side failed: surface every failure instead of letting one error
            // mask the other.
            (execution, proof) => {
                let mut errors = Vec::new();

                if let Err(err) = execution {
                    errors.push(format!("execution failed: {err}"));
                }
                match proof {
                    Err(err) => errors.push(format!("proving failed: {err}")),
                    // The proof completed but the execution didn't, so the cycle count
                    // required for submission is missing and the proof cannot be used.
                    Ok(_) => warn!(
                        filename,
                        "discarding a completed proof because the validation-execute failed"
                    ),
                }

                bail!(errors.join("; "));
            }
        }
    }
}

pub struct FullExecutor<C>
where
    C: ExecutorComponents,
{
    host_executor: HostExecutor,
    client: Arc<C::Prover>,
    pk: Arc<<C::Prover as Prover>::ProvingKey>,
    vk: Arc<SP1VerifyingKey>,
    hooks: C::Hooks,
    config: Config,
}

impl<C> FullExecutor<C>
where
    C: ExecutorComponents,
{
    pub async fn try_new(
        elf: Vec<u8>,
        client: Arc<C::Prover>,
        hooks: C::Hooks,
        config: Config,
    ) -> eyre::Result<Self> {
        // Setup the proving key.
        let pk =
            client.setup(Elf::from(elf.as_slice())).await.map_err(|err| eyre::eyre!("{err}"))?;
        let vk = pk.verifying_key().clone();

        Ok(Self {
            host_executor: HostExecutor,
            client,
            pk: Arc::new(pk),
            vk: Arc::new(vk),
            hooks,
            config,
        })
    }

    /// The hooks attached to this executor.
    pub fn hooks(&self) -> &C::Hooks {
        &self.hooks
    }

    /// Fetch the client input for a program.
    pub fn fetch_client_input(&self, filename: &str) -> eyre::Result<ClientExecutorInput> {
        let client_input = self.host_executor.execute(filename)?;
        Ok(client_input)
    }
}

impl<C> ProgramExecutor<C> for FullExecutor<C>
where
    C: ExecutorComponents,
{
    async fn execute(&self, filename: &str) -> eyre::Result<()> {
        let client_input = self.fetch_client_input(filename)?;
        self.hooks.on_execution_start(&client_input).await?;

        self.process_client(filename, client_input, &self.hooks).await?;

        Ok(())
    }

    fn client(&self) -> Arc<C::Prover> {
        self.client.clone()
    }

    fn pk(&self) -> Arc<<C::Prover as Prover>::ProvingKey> {
        self.pk.clone()
    }

    fn vk(&self) -> Arc<SP1VerifyingKey> {
        self.vk.clone()
    }

    fn config(&self) -> &Config {
        &self.config
    }
}

impl<C> Debug for FullExecutor<C>
where
    C: ExecutorComponents,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FullExecutor").field("config", &self.config).finish()
    }
}
