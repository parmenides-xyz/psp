#![no_main]
sp1_zkvm::entrypoint!(main);

use psp_client_executor::{
    executor::{ClientExecutor, DESERIALIZE_INPUTS},
    io::{ClientExecutorInput, CommittedResult},
    utils::profile_report,
};

pub fn main() {
    let input = profile_report!(DESERIALIZE_INPUTS, {
        let input = sp1_zkvm::io::read_vec();
        bincode::deserialize::<ClientExecutorInput>(&input).unwrap()
    });

    let executor = ClientExecutor;
    let result = executor.execute(input).expect("failed to execute client");

    sp1_zkvm::io::commit::<CommittedResult>(&result);
}
