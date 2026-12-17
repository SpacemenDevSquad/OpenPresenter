use crate::audio::devices::{audio_devices, audio_sink};
use gstreamer::prelude::*;

#[test]
fn devices_have_ids_and_names() {
    // CI machines may have no sound devices: then the list is empty.
    for device in audio_devices() {
        assert!(
            !device.id.is_empty() && !device.name.is_empty(),
            "{device:?}"
        );
    }
}

#[test]
fn a_missing_device_is_silent_and_the_default_needs_none() {
    assert!(audio_sink(None).is_none());
    if crate::gstreamer_setup::init().is_err() {
        return;
    }
    let sink = audio_sink(Some("no such device")).expect("a silent sink");
    assert_eq!(
        sink.factory().map(|factory| factory.name().to_string()),
        Some("fakesink".into())
    );
}
