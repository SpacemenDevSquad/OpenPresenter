use super::{Found, UpdateState};
use ::updates::install::Prepared;

fn found(version: &str) -> Option<Found> {
    Some(Found {
        version: version.into(),
        notes: String::new(),
        download: None,
    })
}

fn ready(version: &str) -> Option<(String, Prepared)> {
    let prepared = Prepared {
        new: "new".into(),
        installed: "installed".into(),
    };
    Some((version.into(), prepared))
}

#[test]
fn a_pre_release_is_noticed_found_or_waiting_and_then_forgotten() {
    let mut state = UpdateState::default();
    assert!(!state.holds_pre_release());
    state.found = found("1.3.0");
    state.ready = ready("1.3.0");
    assert!(!state.holds_pre_release(), "a full version stays");
    state.found = found("1.4.0-beta.1");
    state.ready = None;
    assert!(state.holds_pre_release());
    state.found = None;
    state.ready = ready("1.4.0-beta.1");
    assert!(state.holds_pre_release());
    state.forget_found();
    assert!(state.found.is_none() && state.ready.is_none());
}
