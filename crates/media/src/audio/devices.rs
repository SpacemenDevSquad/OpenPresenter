//! Sound devices (Settings → Audio, ADR-0012): listing them for the user
//! to choose from, and playing the Playback window's preview through the
//! chosen monitoring device.

use crate::gstreamer_setup::device_id;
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
    crate::gstreamer_setup::devices_of("Audio/Sink").unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't list sound devices");
        Vec::new()
    })
}

#[cfg(test)]
#[path = "../../tests/unit/audio/devices.rs"]
mod tests;
