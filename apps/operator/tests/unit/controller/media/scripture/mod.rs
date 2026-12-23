use super::problem;
use scripture::ScriptureError;

#[test]
fn an_unreachable_server_is_said_plainly_and_other_problems_in_full() {
    let unreachable = problem(
        "Couldn't get the list",
        &ScriptureError::Network("io: Connection refused (os error 61)".into()),
    );
    assert!(!unreachable.contains("os error"), "{unreachable}");
    // It reads the same wherever it happens.
    assert_eq!(
        unreachable,
        problem("", &ScriptureError::Network("timed out".into()))
    );
    let damaged = ScriptureError::Damaged("bad json".into());
    assert!(problem("Couldn't get the list", &damaged).contains("bad json"));
    assert_eq!(problem("", &damaged), damaged.to_string());
}
