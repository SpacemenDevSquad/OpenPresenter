use super::*;
use crate::RemoteSettings;

fn state(enabled: bool, allow_new_devices: bool, password: &str) -> RemoteState {
    RemoteState {
        settings: RemoteSettings {
            enabled,
            allow_new_devices,
            password: password.into(),
        },
        keys: ["known".to_owned()].into(),
    }
}

#[test]
fn new_devices_pair_only_with_the_password_while_allowed() {
    assert_eq!(may_pair(&state(true, true, "amen"), "amen"), Ok(()));
    assert_eq!(
        may_pair(&state(true, true, "amen"), "amen "),
        Err(Refusal::WrongPassword)
    );
    assert_eq!(
        may_pair(&state(true, true, "amen"), ""),
        Err(Refusal::WrongPassword)
    );
    assert_eq!(
        may_pair(&state(true, true, ""), ""),
        Err(Refusal::NoPassword)
    );
    assert_eq!(
        may_pair(&state(true, false, "amen"), "amen"),
        Err(Refusal::NewDevicesOff)
    );
    assert_eq!(
        may_pair(&state(false, true, "amen"), "amen"),
        Err(Refusal::RemoteOff)
    );
}

#[test]
fn paired_devices_stay_while_the_remote_is_on_even_when_new_ones_are_not_allowed() {
    assert_eq!(may_stay(&state(true, false, ""), "known"), Ok(()));
    assert_eq!(
        may_stay(&state(true, true, "amen"), "stranger"),
        Err(Refusal::UnknownDevice)
    );
    assert_eq!(
        may_stay(&state(false, true, "amen"), "known"),
        Err(Refusal::RemoteOff)
    );
}

#[test]
fn every_device_gets_a_different_long_key() {
    let first = new_key().expect("random");
    let second = new_key().expect("random");
    assert_ne!(first, second);
    assert!(first.len() >= 32);
}

#[test]
fn device_names_are_tidied_and_never_empty() {
    assert_eq!(clean_name("  Pastor's \n  phone "), "Pastor's phone");
    assert_eq!(clean_name("\u{7}"), "Remote");
    assert_eq!(clean_name(""), "Remote");
    assert!(clean_name(&"x".repeat(500)).chars().count() < 500);
}
