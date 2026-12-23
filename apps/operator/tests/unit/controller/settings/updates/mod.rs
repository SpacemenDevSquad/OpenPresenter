use super::check_failed;
use ::updates::UpdateError;

#[test]
fn an_unreachable_server_is_said_plainly_and_other_problems_in_full() {
    let unreachable = check_failed(&UpdateError::Network("dns error: no record".into()));
    assert!(!unreachable.contains("dns"), "{unreachable}");
    let damaged = check_failed(&UpdateError::Damaged("bad json".into()));
    assert!(damaged.contains("bad json"));
    assert_ne!(check_failed(&UpdateError::BadSignature), unreachable);
}
