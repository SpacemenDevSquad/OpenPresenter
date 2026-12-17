use crate::controller::media::audio::{choice_at, choices};

fn speakers() -> media::AudioDevice {
    media::AudioDevice {
        id: "BuiltInSpeakerDevice".into(),
        name: "MacBook Pro Speakers".into(),
    }
}

#[test]
fn the_default_comes_first_and_is_chosen_when_nothing_is_saved() {
    let (names, ids, index) = choices(&[speakers()], None);
    assert_eq!(names, ["System Default", "MacBook Pro Speakers"]);
    assert_eq!(ids, [None, Some("BuiltInSpeakerDevice".into())]);
    assert_eq!(index, 0);
    assert_eq!(choice_at(&ids, 0), Some(None));
    assert_eq!(choice_at(&ids, 5), None);
}

#[test]
fn a_saved_device_is_chosen_or_shown_as_disconnected() {
    let saved = ("BuiltInSpeakerDevice".to_string(), "Speakers".to_string());
    let (_, _, index) = choices(&[speakers()], Some(&saved));
    assert_eq!(index, 1);
    let mixer = ("usb-mixer".to_string(), "Sound Board".to_string());
    let (names, ids, index) = choices(&[speakers()], Some(&mixer));
    assert_eq!(names[index], "Sound Board (disconnected)");
    assert_eq!(ids[index], Some("usb-mixer".into()));
}
