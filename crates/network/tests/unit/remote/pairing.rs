use super::*;
use crate::RemoteSettings;

fn state(allow_new_devices: bool, require_password: bool, password: &str) -> RemoteState {
    RemoteState {
        settings: RemoteSettings {
            allow_controller: true,
            allow_new_devices,
            require_password,
            password: password.into(),
        },
        devices: [("known".to_owned(), "Phone".to_owned())].into(),
        ..RemoteState::default()
    }
}

#[test]
fn new_devices_pair_with_the_password_only_when_it_is_required() {
    assert_eq!(may_pair(&state(true, true, "amen"), "amen"), Ok(()));
    assert_eq!(
        may_pair(&state(true, true, "amen"), "amen "),
        Err(Refusal::WrongPassword)
    );
    assert_eq!(
        may_pair(&state(true, true, "amen"), ""),
        Err(Refusal::WrongPassword)
    );
    assert_eq!(may_pair(&state(true, false, "amen"), ""), Ok(()));
    assert_eq!(may_pair(&state(true, false, ""), "anything"), Ok(()));
}

#[test]
fn a_required_password_that_was_never_set_lets_nobody_pair() {
    assert_eq!(
        may_start_pairing(&state(true, true, "")),
        Err(Refusal::NoPassword)
    );
    assert_eq!(
        may_pair(&state(true, true, ""), ""),
        Err(Refusal::NoPassword)
    );
}

#[test]
fn nobody_pairs_while_new_devices_or_controllers_are_off() {
    assert_eq!(
        may_start_pairing(&state(false, false, "")),
        Err(Refusal::NewDevicesOff)
    );
    let mut controller_off = state(true, false, "");
    controller_off.settings.allow_controller = false;
    assert_eq!(may_pair(&controller_off, ""), Err(Refusal::ControllerOff));
}

#[test]
fn paired_devices_stay_while_controllers_are_allowed_even_when_new_ones_are_not() {
    assert_eq!(may_stay(&state(false, true, ""), "known"), Ok(()));
    assert_eq!(
        may_stay(&state(true, true, "amen"), "stranger"),
        Err(Refusal::UnknownDevice)
    );
    let mut controller_off = state(true, true, "amen");
    controller_off.settings.allow_controller = false;
    assert_eq!(
        may_stay(&controller_off, "known"),
        Err(Refusal::ControllerOff)
    );
}

#[test]
fn devices_are_told_what_they_may_do() {
    assert_eq!(
        options(&state(true, false, "")),
        Reply::Options {
            controller: true,
            new_devices: true,
            password: false
        }
    );
    let mut controller_off = state(true, true, "amen");
    controller_off.settings.allow_controller = false;
    assert_eq!(
        options(&controller_off),
        Reply::Options {
            controller: false,
            new_devices: false,
            password: true
        }
    );
}

#[test]
fn every_device_gets_a_different_long_secret() {
    let first = new_secret().expect("random");
    let second = new_secret().expect("random");
    assert_ne!(first, second);
    assert_eq!(first.len(), 64);
}

#[test]
fn device_names_are_tidied_kept_short_and_never_empty() {
    assert_eq!(clean_name("  Pastor's \n  phone "), "Pastor's phone");
    assert_eq!(clean_name("\u{7}"), "Remote");
    assert_eq!(clean_name(""), "Remote");
    assert_eq!(clean_name(&"x".repeat(500)).chars().count(), LONGEST_NAME);
    // Cut at the limit, it doesn't end in a space.
    let cut = clean_name("Nineteen characters go here");
    assert!(!cut.ends_with(' '), "{cut:?}");
}

#[test]
fn names_cannot_hide_characters_or_turn_text_backward() {
    // A right-to-left override would show "iPhone" as something else.
    assert_eq!(clean_name("evil\u{202E}enohPi"), "evilenohPi");
    assert_eq!(clean_name("Pas\u{200B}tor\u{FEFF}"), "Pastor");
    assert_eq!(clean_name("\u{200B}\u{2066}"), "Remote");
    // Accents, other languages and emoji joined together stay.
    assert_eq!(clean_name("Música 👨‍👩‍👧"), "Música 👨‍👩‍👧");
    // Markup is kept as the plain text it is, and only ever shown as text.
    assert_eq!(clean_name("<b>Hi</b>"), "<b>Hi</b>");
}
