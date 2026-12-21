#![cfg_attr(not(test), warn(unused_crate_dependencies))]

use sp1_sdk::SP1ProofMode;
use std::path::PathBuf;

mod executor_components;
pub use executor_components::{ExecutorComponents, PluckExecutorComponents};

mod full_executor;
pub use full_executor::{build_executor, FullExecutor, ProgramExecutor};

mod hooks;
pub use hooks::ExecutionHooks;

mod host_executor;
pub use host_executor::HostExecutor;

#[derive(Debug, Default)]
pub struct Config {
    pub stdin_dir: Option<PathBuf>,
    pub prove_mode: Option<SP1ProofMode>,
    pub skip_client_execution: bool,
}

impl Config {
    pub fn new() -> Self {
        Self { stdin_dir: None, prove_mode: None, skip_client_execution: false }
    }
}
