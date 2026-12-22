use csv::{Writer, WriterBuilder};
use psp_client_executor::{
    executor::{ClientExecutor, DESERIALIZE_INPUTS, PROGRAM_EXECUTION},
    io::CommittedResult,
};
use psp_host_executor::ExecutionHooks;
use sp1_core_executor::SyscallCode;
use sp1_sdk::ExecutionReport;
use std::{
    fs::{File, OpenOptions},
    path::PathBuf,
    time::{Duration, Instant},
};
use strum::IntoEnumIterator;

#[derive(Debug)]
pub struct PersistExecutionReport {
    filename: String,
    report_path: PathBuf,
    benchmark: bool,
}

impl PersistExecutionReport {
    pub fn new(filename: String, report_path: PathBuf, benchmark: bool) -> Self {
        Self { filename, report_path, benchmark }
    }

    fn write_header(&self, writer: &mut Writer<File>) -> csv::Result<()> {
        let mut headers = vec!["filename".to_string()];

        // Add cycle count headers
        headers.push("total_cycles_count".to_string());
        headers.push("deserialize_inputs_cycles_count".to_string());
        headers.push("program_execution_cycles_count".to_string());
        headers.push("syscalls_count".to_string());
        headers.push("prover_gas".to_string());

        // Add per-syscall headers
        for s in SyscallCode::iter() {
            headers.push(s.to_string().to_lowercase());
        }

        writer.write_record(&headers)
    }

    fn write_record(
        &self,
        writer: &mut Writer<File>,
        execution_report: &ExecutionReport,
    ) -> csv::Result<()> {
        let mut record = vec![self.filename.clone()];

        record.push(execution_report.total_instruction_count().to_string());
        record
            .push(execution_report.cycle_tracker.get(DESERIALIZE_INPUTS).unwrap_or(&0).to_string());
        record
            .push(execution_report.cycle_tracker.get(PROGRAM_EXECUTION).unwrap_or(&0).to_string());
        record.push(execution_report.total_syscall_count().to_string());
        record.push(execution_report.gas().unwrap_or_default().to_string());

        // Add per-syscall counts
        for s in SyscallCode::iter() {
            record.push(execution_report.syscall_counts[s].to_string());
        }

        writer.write_record(&record)
    }
}

impl ExecutionHooks for PersistExecutionReport {
    async fn on_execution_end(
        &self,
        result: &CommittedResult,
        execution_report: &ExecutionReport,
        execution_duration: Duration,
    ) -> eyre::Result<()> {
        if self.benchmark {
            println!("PSP_EXECUTION {} {}", execution_duration.as_nanos(), result.results);
        }
        println!("{}", result.results);
        println!("\nExecution report:\n{execution_report}");

        // Open the file for appending or create it if it doesn't exist
        let file = OpenOptions::new().append(true).create(true).open(self.report_path.clone())?;

        // Check if the file is empty
        let file_is_empty = file.metadata()?.len() == 0;
        let mut writer = WriterBuilder::new().from_writer(file);

        if file_is_empty {
            self.write_header(&mut writer)?;
        }

        self.write_record(&mut writer, execution_report)?;

        writer.flush()?;

        Ok(())
    }

    fn on_proof_verified(
        &self,
        result: &CommittedResult,
        proving_duration: Duration,
        verification_duration: Duration,
    ) -> eyre::Result<()> {
        if self.benchmark {
            println!(
                "PSP_VERIFIED {} {} {}",
                proving_duration.as_nanos(),
                verification_duration.as_nanos(),
                result.results
            );

            // Run the same executor natively after both SP1 timers have stopped.
            let source = result.source.clone();
            let start = Instant::now();
            let native = ClientExecutor.execute(source)?;
            println!("PSP_NATIVE {} {}", start.elapsed().as_nanos(), native.results);
        }
        Ok(())
    }
}
