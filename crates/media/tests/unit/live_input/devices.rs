use crate::live_input::devices::{sound_inputs, video_inputs};

#[test]
fn inputs_have_ids_and_names() {
    // CI machines may have no cameras or microphones: then the lists
    // are empty.
    for device in video_inputs().into_iter().chain(sound_inputs()) {
        assert!(
            !device.id.is_empty() && !device.name.is_empty(),
            "{device:?}"
        );
    }
}
