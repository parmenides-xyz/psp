use serde::{Deserialize, Serialize};

pub type ClientExecutorInput = String;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommittedResult {
    pub source: String,
    pub results: String,
}
