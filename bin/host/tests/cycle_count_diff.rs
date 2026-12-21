use std::{env, fs::File, io::Write, sync::Arc, time::Duration};

use madato::{mk_table, types::TableRow};
use psp_client_executor::{
    executor::{DESERIALIZE_INPUTS, PROGRAM_EXECUTION},
    io::CommittedResult,
};
use psp_host_executor::{
    build_executor, Config, ExecutionHooks, PluckExecutorComponents, ProgramExecutor,
};
use serde::{Deserialize, Serialize};
use sp1_sdk::{include_elf, CpuProver, ExecutionReport};
use thousands::Separable;

fn required_cycle_count(report: &ExecutionReport, label: &str) -> eyre::Result<u64> {
    report.cycle_tracker.get(label).copied().ok_or_else(|| {
        eyre::eyre!(
            "missing required cycle counter `{label}`; run this test with `--features cycle-tracking`"
        )
    })
}

fn format_diff_percentage(initial: u64, current: u64) -> String {
    if initial == 0 {
        "N/A".to_string()
    } else {
        format!("{:.2}", (current as f64 - initial as f64) / initial as f64 * 100.0)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_in_zkvm() {
    // Intialize the environment variables.
    dotenv::dotenv().ok();

    let is_base_branch = env::var("BASE_BRANCH").is_ok();

    let config = Config { stdin_dir: None, prove_mode: None, skip_client_execution: false };

    let elf = include_elf!("psp-client").to_vec();
    let client = Arc::new(CpuProver::new().await);

    let executor = build_executor::<PluckExecutorComponents<_, CpuProver>>(
        elf,
        client,
        Hook::new(is_base_branch),
        config,
    )
    .await
    .unwrap();

    let filename = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/executor/host/tests/fixtures/coin_and.pluck"
    );
    executor.execute(filename).await.unwrap();
}

enum Hook {
    WithCurrentDev,
    OnBaseBranch,
}

impl Hook {
    pub fn new(is_base_branch: bool) -> Self {
        if is_base_branch {
            Self::OnBaseBranch
        } else {
            Self::WithCurrentDev
        }
    }
}

impl ExecutionHooks for Hook {
    async fn on_execution_end(
        &self,
        _result: &CommittedResult,
        execution_report: &ExecutionReport,
        _execution_duration: Duration,
    ) -> eyre::Result<()> {
        match self {
            Hook::WithCurrentDev => {
                let stats = Stats {
                    total_cycle_count: execution_report.total_instruction_count(),
                    deserialize_inputs: required_cycle_count(execution_report, DESERIALIZE_INPUTS)?,
                    program_execution_cycles_count: required_cycle_count(
                        execution_report,
                        PROGRAM_EXECUTION,
                    )?,
                    syscall_count: execution_report.total_syscall_count(),
                    prover_gas: execution_report.gas().unwrap_or_default(),
                };

                serde_json::to_writer(File::create("cycle_stats.json")?, &stats)?;
            }
            Hook::OnBaseBranch => {
                let path = env::var("GITHUB_OUTPUT")?;
                let current_dev_stats =
                    serde_json::from_reader::<_, Stats>(File::open("cycle_stats.json")?)?;
                let mut output_file = File::options().create(true).append(true).open(path)?;

                let row = |label: &str, initial: u64, current: u64| {
                    let mut r = TableRow::new();

                    r.insert("Program".to_string(), label.to_string());
                    r.insert("Base Branch".to_string(), initial.separate_with_commas());
                    r.insert("Current PR".to_string(), current.separate_with_commas());
                    r.insert(
                        "Diff".to_string(),
                        (current as i64 - initial as i64).separate_with_commas(),
                    );
                    r.insert("Diff (%)".to_string(), format_diff_percentage(initial, current));
                    r
                };

                let table = mk_table(
                    &[
                        row(
                            "Total Cycle Count",
                            execution_report.total_instruction_count(),
                            current_dev_stats.total_cycle_count,
                        ),
                        row(
                            "Inputs deserialization",
                            required_cycle_count(execution_report, DESERIALIZE_INPUTS)?,
                            current_dev_stats.deserialize_inputs,
                        ),
                        row(
                            "Program Execution",
                            required_cycle_count(execution_report, PROGRAM_EXECUTION)?,
                            current_dev_stats.program_execution_cycles_count,
                        ),
                        row(
                            "Syscall Count",
                            execution_report.total_syscall_count(),
                            current_dev_stats.syscall_count,
                        ),
                        row(
                            "Prover Gas",
                            execution_report.gas().unwrap_or_default(),
                            current_dev_stats.prover_gas,
                        ),
                    ],
                    &None,
                );

                println!("{table}");

                writeln!(output_file, "EXECUTION_REPORT<<EOF")?;
                writeln!(output_file, "{table}")?;
                writeln!(output_file, "EOF")?;
            }
        }

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Stats {
    pub total_cycle_count: u64,
    pub deserialize_inputs: u64,
    pub program_execution_cycles_count: u64,
    pub syscall_count: u64,
    pub prover_gas: u64,
}

#[test]
fn missing_required_cycle_count_is_an_error() {
    let error = required_cycle_count(&ExecutionReport::default(), DESERIALIZE_INPUTS).unwrap_err();

    assert!(error.to_string().contains(DESERIALIZE_INPUTS));
}

#[test]
fn zero_baseline_percentage_is_not_available() {
    assert_eq!(format_diff_percentage(0, 0), "N/A");
    assert_eq!(format_diff_percentage(100, 105), "5.00");
}
