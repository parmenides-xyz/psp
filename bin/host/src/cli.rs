use std::path::PathBuf;

use clap::Parser;
use psp_host_executor::Config;
use sp1_sdk::SP1ProofMode;

/// The arguments for the host executable.
#[derive(Debug, Clone, Parser)]
pub struct HostArgs {
    /// The Pluck program to execute.
    #[clap(long)]
    pub filename: String,

    /// Whether to generate a proof or just execute the program.
    #[clap(long)]
    pub prove: bool,

    /// Report separate execution, proof, verification, and native inference timings.
    #[clap(long, requires = "prove")]
    pub benchmark: bool,

    /// The path to the CSV file containing the execution data.
    #[clap(long, default_value = "report.csv")]
    pub report_path: PathBuf,
}

impl HostArgs {
    pub async fn as_config(&self) -> eyre::Result<Config> {
        let config = Config {
            stdin_dir: None,
            prove_mode: self.prove.then_some(SP1ProofMode::Compressed),
            skip_client_execution: false,
        };

        Ok(config)
    }
}
