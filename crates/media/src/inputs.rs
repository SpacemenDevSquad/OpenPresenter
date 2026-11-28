//! Cameras, capture cards and sound inputs (ADR-0073): the lists a Live
//! Video element chooses from. Only the output engine opens them.

use crate::audio::device_id;
use gstreamer as gst;
use gstreamer::prelude::*;
use model::InputDevice;

/// Every camera and capture card plugged in now, by name. Takes GStreamer
/// a moment (like [`crate::audio_devices`]): call it off the UI thread.
pub fn video_inputs() -> Vec<InputDevice> {
    inputs("Video/Source")
}

/// Every sound input plugged in now (microphones, and capture cards'
/// sound), by name. Call it off the UI thread.
pub fn sound_inputs() -> Vec<InputDevice> {
    inputs("Audio/Source")
}

fn inputs(class: &str) -> Vec<InputDevice> {
    if crate::gstreamer_setup::init().is_err() {
        return Vec::new();
    }
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    if let Err(error) = monitor.start() {
        tracing::warn!(%error, class, "couldn't list input devices");
        return Vec::new();
    }
    let mut devices: Vec<InputDevice> = monitor
        .devices()
        .iter()
        .map(|device| InputDevice {
            id: device_id(device),
            name: device.display_name().to_string(),
        })
        .collect();
    monitor.stop();
    devices.sort_by_key(|device| device.name.to_lowercase());
    devices.dedup_by(|a, b| a.id == b.id);
    devices
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
