use psp_client_executor::{
    executor::ClientExecutor,
    io::{ClientExecutorInput, CommittedResult},
};
use psp_host_executor::HostExecutor;

const ABS_TOL: f64 = 1e-9;
const REL_TOL: f64 = 1e-9;

fn approx_eq(a: f64, b: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return false;
    }
    if !a.is_finite() || !b.is_finite() {
        return a == b;
    }
    let diff = (a - b).abs();
    diff <= ABS_TOL || diff <= REL_TOL * a.abs().max(b.abs())
}

#[test]
fn test_e2e_pluck() {
    let filename = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/coin_and.pluck");
    let result = run_e2e(HostExecutor, ClientExecutor, filename);

    let expected: Vec<pluck::QueryResult> =
        serde_json::from_str(include_str!("fixtures/coin_and.expected.json")).unwrap();
    let expected = serde_json::to_value(expected).unwrap();
    let mut actual: serde_json::Value = serde_json::from_str(&result.results).unwrap();

    assert_eq!(result.source, include_str!("fixtures/coin_and.pluck"));
    let actual_items = actual[0]["kind"]["items"].as_array_mut().unwrap();
    let expected_items = expected[0]["kind"]["items"].as_array().unwrap();
    assert_eq!(actual_items.len(), expected_items.len());
    for (actual_item, expected_item) in actual_items.iter_mut().zip(expected_items) {
        assert!(approx_eq(
            actual_item["log_probability"].as_f64().unwrap(),
            expected_item["log_probability"].as_f64().unwrap(),
        ));
        actual_item["log_probability"] = expected_item["log_probability"].clone();
    }
    assert_eq!(actual, expected);
}

fn run_e2e(
    host_executor: HostExecutor,
    client_executor: ClientExecutor,
    filename: &str,
) -> CommittedResult {
    // Execute the host.
    let client_input = host_executor.execute(filename).expect("failed to execute host");

    // Execute the client.
    let result = client_executor.execute(client_input.clone()).expect("failed to execute client");

    // Save the client input to a buffer.
    let buffer = bincode::serialize(&client_input).unwrap();

    // Load the client input from a buffer.
    let input: ClientExecutorInput = bincode::deserialize(&buffer).unwrap();
    assert_eq!(input, client_input);

    result
}
