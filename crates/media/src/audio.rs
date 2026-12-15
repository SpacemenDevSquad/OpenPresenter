//! Sound devices (Settings → Audio, ADR-0012): listing them for the user
//! to choose from, and playing the Playback window's preview through the
//! chosen monitoring device.

use gstreamer as gst;
use gstreamer::prelude::*;

/// A sound output device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    /// The same on every run (the system's own id for it where there is
    /// one); what is saved.
    pub id: String,
    /// What the user sees, such as "MacBook Pro Speakers".
    pub name: String,
}

/// Every sound output device plugged in now, by name. Takes GStreamer 40
/// to 150 ms: call it off the UI thread.
pub fn audio_devices() -> Vec<AudioDevice> {
    let mut devices: Vec<AudioDevice> = sink_devices()
        .iter()
        .map(|device| AudioDevice {
            id: device_id(device),
            name: device.display_name().to_string(),
        })
        .collect();
    devices.sort_by_key(|device| device.name.to_lowercase());
    devices.dedup_by(|a, b| a.id == b.id);
    devices
}

/// The audio sink for device `id`: `None` for the computer's default
/// output (`id` `None`), a sink that plays nothing (keeping time) if the
/// device isn't plugged in. Lists the devices (40 to 150 ms).
pub(crate) fn audio_sink(id: Option<&str>) -> Option<gst::Element> {
    let id = id?;
    let device = sink_devices()
        .into_iter()
        .find(|device| device_id(device) == id);
    device
        .and_then(|device| {
            device
                .create_element(None)
                .map_err(|error| tracing::warn!(%error, "couldn't open the sound device"))
                .ok()
        })
        .or_else(|| {
            tracing::info!(device = id, "the sound device isn't plugged in: silent");
            gst::ElementFactory::make("fakesink")
                .property("sync", true)
                .build()
                .ok()
        })
}

fn sink_devices() -> Vec<gst::Device> {
    if crate::gstreamer_setup::init().is_err() {
        return Vec::new();
    }
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Audio/Sink"), None);
    if let Err(error) = monitor.start() {
        tracing::warn!(%error, "couldn't list sound devices");
        return Vec::new();
    }
    let devices = monitor.devices().into_iter().collect();
    monitor.stop();
    devices
}

/// A device's id, the same on every run: its system's own id where
/// GStreamer gives one (macOS `unique-id`, and `avf.unique_id` for
/// cameras, ADR-0013; Windows `device.id`, PipeWire
/// and PulseAudio node and device names), else its name.
///
/// Must match `device_id` in the output engine (`apps/output/src/audio.rs`),
/// which finds the Audio Output device by it.
pub fn device_id(device: &gst::Device) -> String {
    const KEYS: [&str; 5] = [
        "unique-id",
        "avf.unique_id",
        "device.id",
        "node.name",
        "device.name",
    ];
    device
        .properties()
        .and_then(|properties| {
            KEYS.iter()
                .find_map(|key| properties.get::<String>(*key).ok())
        })
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| device.display_name().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
