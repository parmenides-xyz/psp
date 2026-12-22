use std::{future::Future, time::Duration};

use psp_client_executor::io::{ClientExecutorInput, CommittedResult};
use sp1_sdk::{ExecutionReport, SP1VerifyingKey};

pub trait ExecutionHooks: Send {
    fn on_execution_start(
        &self,
        _client_input: &ClientExecutorInput,
    ) -> impl Future<Output = eyre::Result<()>> + Send {
        async { Ok(()) }
    }

    fn on_execution_end(
        &self,
        _result: &CommittedResult,
        _execution_report: &ExecutionReport,
        _execution_duration: Duration,
    ) -> impl Future<Output = eyre::Result<()>> {
        async { Ok(()) }
    }

    fn on_proving_start(
        &self,
        _client_input: &ClientExecutorInput,
    ) -> impl Future<Output = eyre::Result<()>> {
        async { Ok(()) }
    }

    /// Report the public output once verification and the source check succeed.
    fn on_proof_verified(
        &self,
        _result: &CommittedResult,
        _proving_duration: Duration,
        _verification_duration: Duration,
    ) -> eyre::Result<()> {
        Ok(())
    }

    /// Called when a program fails at any stage, so hooks can release per-program state (e.g.
    /// in-progress gauges) that the success callbacks would otherwise have cleaned up.
    fn on_program_failed(
        &self,
        _client_input: &ClientExecutorInput,
    ) -> impl Future<Output = eyre::Result<()>> {
        async { Ok(()) }
    }

    fn on_proving_end(
        &self,
        _client_input: &ClientExecutorInput,
        _proof_bytes: &[u8],
        _vk: &SP1VerifyingKey,
        _cycle_count: Option<u64>,
        _proving_duration: Duration,
    ) -> impl Future<Output = eyre::Result<()>> {
        async { Ok(()) }
    }
}

impl ExecutionHooks for () {}

/// Combine the results of two independent hooks, surfacing both errors when both fail.
fn combine(first: eyre::Result<()>, second: eyre::Result<()>) -> eyre::Result<()> {
    match (first, second) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(err), Ok(())) | (Ok(()), Err(err)) => Err(err),
        (Err(first), Err(second)) => Err(eyre::eyre!("{first}; {second}")),
    }
}

/// Fans out every hook callback to a pair of hooks, in order.
///
/// This lets a binary run several independent hooks at once (e.g. a proof reporter
/// alongside a metrics collector). Nest tuples to compose more than two.
///
/// The hooks are independent, so both are always invoked even when the first one fails —
/// otherwise one hook's error would silently skip the other's bookkeeping (e.g. releasing an
/// in-progress gauge). Errors from both are surfaced.
impl<A, B> ExecutionHooks for (A, B)
where
    A: ExecutionHooks + Sync,
    B: ExecutionHooks + Sync,
{
    async fn on_execution_start(&self, client_input: &ClientExecutorInput) -> eyre::Result<()> {
        combine(
            self.0.on_execution_start(client_input).await,
            self.1.on_execution_start(client_input).await,
        )
    }

    async fn on_execution_end(
        &self,
        result: &CommittedResult,
        execution_report: &ExecutionReport,
        execution_duration: Duration,
    ) -> eyre::Result<()> {
        combine(
            self.0.on_execution_end(result, execution_report, execution_duration).await,
            self.1.on_execution_end(result, execution_report, execution_duration).await,
        )
    }

    async fn on_proving_start(&self, client_input: &ClientExecutorInput) -> eyre::Result<()> {
        combine(
            self.0.on_proving_start(client_input).await,
            self.1.on_proving_start(client_input).await,
        )
    }

    fn on_proof_verified(
        &self,
        result: &CommittedResult,
        proving_duration: Duration,
        verification_duration: Duration,
    ) -> eyre::Result<()> {
        combine(
            self.0.on_proof_verified(result, proving_duration, verification_duration),
            self.1.on_proof_verified(result, proving_duration, verification_duration),
        )
    }

    async fn on_program_failed(&self, client_input: &ClientExecutorInput) -> eyre::Result<()> {
        combine(
            self.0.on_program_failed(client_input).await,
            self.1.on_program_failed(client_input).await,
        )
    }

    async fn on_proving_end(
        &self,
        client_input: &ClientExecutorInput,
        proof_bytes: &[u8],
        vk: &SP1VerifyingKey,
        cycle_count: Option<u64>,
        proving_duration: Duration,
    ) -> eyre::Result<()> {
        combine(
            self.0
                .on_proving_end(client_input, proof_bytes, vk, cycle_count, proving_duration)
                .await,
            self.1
                .on_proving_end(client_input, proof_bytes, vk, cycle_count, proving_duration)
                .await,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A hook that always fails its callbacks.
    struct FailingHook;

    impl ExecutionHooks for FailingHook {
        async fn on_program_failed(&self, _client_input: &ClientExecutorInput) -> eyre::Result<()> {
            eyre::bail!("failing hook")
        }
    }

    /// A hook that counts its callbacks.
    #[derive(Default)]
    struct CountingHook {
        calls: AtomicUsize,
    }

    impl ExecutionHooks for CountingHook {
        async fn on_program_failed(&self, _client_input: &ClientExecutorInput) -> eyre::Result<()> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    /// The second hook must run even when the first one fails, or one hook's error would
    /// silently skip the other's per-program cleanup (e.g. releasing an in-progress gauge).
    #[tokio::test]
    async fn tuple_fan_out_runs_both_hooks_even_when_the_first_fails() {
        let hooks = (FailingHook, CountingHook::default());

        let result = hooks
            .on_program_failed(
                &"(query coin-and (Marginal (and (flip 0.5) (flip 0.3))))".to_string(),
            )
            .await;

        assert!(result.is_err());
        assert_eq!(hooks.1.calls.load(Ordering::SeqCst), 1);
    }
}
