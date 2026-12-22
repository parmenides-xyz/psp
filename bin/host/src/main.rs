#![cfg_attr(not(test), warn(unused_crate_dependencies))]

use std::sync::Arc;

use clap::Parser;
use execute::PersistExecutionReport;
use psp_host_executor::{build_executor, PluckExecutorComponents, ProgramExecutor};
use sp1_sdk::{env::EnvProver, include_elf};
use tracing_subscriber::{
    filter::EnvFilter, fmt, prelude::__tracing_subscriber_SubscriberExt, util::SubscriberInitExt,
};

mod execute;

mod cli;
use cli::HostArgs;

#[tokio::main]
async fn main() -> eyre::Result<()> {
    // Initialize the environment variables.
    dotenv::dotenv().ok();

    if std::env::var("RUST_LOG").is_err() {
        std::env::set_var("RUST_LOG", "info");
    }

    // Initialize the logger.
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::from_default_env()
                .add_directive("sp1_core_machine=warn".parse().unwrap())
                .add_directive("sp1_core_executor::executor=warn".parse().unwrap())
                .add_directive("sp1_prover=warn".parse().unwrap()),
        )
        .init();

    // Parse the command line arguments.
    let args = HostArgs::parse();
    let filename = args.filename.clone();
    let report_path = args.report_path.clone();
    let config = args.as_config().await?;
    let persist_execution_report =
        PersistExecutionReport::new(filename.clone(), report_path, args.benchmark);

    let prover_client = Arc::new(EnvProver::new().await);

    let elf = include_elf!("psp-client").to_vec();

    let executor = build_executor::<PluckExecutorComponents<_>>(
        elf,
        prover_client,
        persist_execution_report,
        config,
    )
    .await?;

    executor.execute(&filename).await?;

    Ok(())
}
