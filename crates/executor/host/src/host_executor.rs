use psp_client_executor::io::ClientExecutorInput;

#[derive(Debug, Clone)]
pub struct HostExecutor;

impl HostExecutor {
    pub fn execute(&self, filename: &str) -> std::io::Result<ClientExecutorInput> {
        std::fs::read_to_string(filename)
    }
}
