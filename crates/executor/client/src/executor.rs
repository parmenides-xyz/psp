use pluck::PluckContext;

use crate::io::{ClientExecutorInput, CommittedResult};

pub const DESERIALIZE_INPUTS: &str = "deserialize inputs";
pub const PROGRAM_EXECUTION: &str = "program execution";

#[derive(Debug, Clone)]
pub struct ClientExecutor;

impl ClientExecutor {
    pub fn execute(
        &self,
        input: ClientExecutorInput,
    ) -> Result<CommittedResult, serde_json::Error> {
        let results = profile_report!(PROGRAM_EXECUTION, { PluckContext::new().run(&input) });

        Ok(CommittedResult { source: input, results: serde_json::to_string(&results)? })
    }
}
