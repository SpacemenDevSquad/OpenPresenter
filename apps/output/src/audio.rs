//! The sound device videos play through (Settings → Audio → Audio Output,
//! ADR-0046).
//!
//! Finding devices takes GStreamer 40 to 150 ms, too long for the window
//! thread. So while a device is chosen, a small thread keeps GStreamer's
//! device monitor running and the list of devices up to date (devices
//! plugged in or out), and says when it changes. Starting a video then
//! only looks the device up in that list.
//!
//! The computer's default output needs no list: playbin picks it.

use gstreamer as gst;
use gstreamer::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Where a video's sound goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The computer's default output.
    Default,
    /// The chosen device.
    Device,
    /// Nowhere: the chosen device isn't plugged in.
    Silent,
}

/// The chosen sound device and the devices plugged in now.
#[derive(Default)]
pub struct AudioOutput {
    /// The chosen device's id; `None` for the default output.
    chosen: Option<String>,
    devices: Arc<Mutex<HashMap<String, gst::Device>>>,
    watcher: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

impl AudioOutput {
    /// Chooses a device by id (`None`: the default output). While one is
    /// chosen, `changed` is called (on another thread) when the devices
    /// are first found and whenever one is plugged in or out.
    pub fn choose(&mut self, device: Option<String>, changed: impl Fn() + Send + 'static) {
        if device == self.chosen {
            return;
        }
        self.stop_watching();
        self.chosen = device;
        if self.chosen.is_some() {
            self.watch(changed);
        }
    }

    /// Where a video starting now sends its sound.
    pub fn route(&self) -> Route {
        match &self.chosen {
            None => Route::Default,
            Some(id) => match self.devices.lock() {
                Ok(devices) if devices.contains_key(id) => Route::Device,
                _ => Route::Silent,
            },
        }
    }

    /// The audio sink for a video starting now: `None` for the default
    /// output; a sink that plays nothing (keeping time) if the chosen device
    /// isn't plugged in.
    pub fn sink(&self) -> Option<gst::Element> {
        let id = self.chosen.as_ref()?;
        let device = self
            .devices
            .lock()
            .ok()
            .and_then(|devices| devices.get(id).cloned());
        let made = device.and_then(|device| {
            device
                .create_element(None)
                .map_err(|error| tracing::warn!(%error, "couldn't open the sound device"))
                .ok()
        });
        made.or_else(silent_sink)
    }

    /// The chosen device failed while playing (unplugged): it counts as
    /// gone until the device monitor sees it again.
    pub fn lost(&mut self) {
        if let (Some(id), Ok(mut devices)) = (&self.chosen, self.devices.lock()) {
            devices.remove(id);
        }
    }

    fn watch(&mut self, changed: impl Fn() + Send + 'static) {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let devices = self.devices.clone();
        let spawned = std::thread::Builder::new()
            .name("audio-devices".into())
            .spawn(move || {
                if let Err(error) = gst::init() {
                    tracing::warn!(%error, "couldn't start GStreamer");
                    return;
                }
                let monitor = gst::DeviceMonitor::new();
                monitor.add_filter(Some("Audio/Sink"), None);
                if let Err(error) = monitor.start() {
                    tracing::warn!(%error, "couldn't list sound devices");
                    return;
                }
                if let Ok(mut known) = devices.lock() {
                    *known = monitor
                        .devices()
                        .into_iter()
                        .map(|device| (device_id(&device), device))
                        .collect();
                }
                changed();
                let bus = monitor.bus();
                while !stopping.load(Ordering::Relaxed) {
                    let Some(message) = bus.timed_pop(gst::ClockTime::from_mseconds(200)) else {
                        continue;
                    };
                    let updated = match message.view() {
                        gst::MessageView::DeviceAdded(added) => {
                            let device = added.device();
                            devices
                                .lock()
                                .map(|mut known| known.insert(device_id(&device), device))
                                .is_ok()
                        }
                        gst::MessageView::DeviceRemoved(removed) => {
                            let device = removed.device();
                            devices
                                .lock()
                                .map(|mut known| known.remove(&device_id(&device)))
                                .is_ok()
                        }
                        _ => false,
                    };
                    if updated {
                        changed();
                    }
                }
                monitor.stop();
            });
        match spawned {
            Ok(handle) => self.watcher = Some((stop, handle)),
            Err(error) => tracing::warn!(%error, "couldn't start watching sound devices"),
        }
    }

    fn stop_watching(&mut self) {
        if let Some((stop, handle)) = self.watcher.take() {
            stop.store(true, Ordering::Relaxed);
            // It checks `stop` every 200 ms.
            let _ = handle.join();
        }
        if let Ok(mut devices) = self.devices.lock() {
            devices.clear();
        }
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        self.stop_watching();
    }
}

/// A sink that plays nothing but keeps time, so the picture runs as usual.
fn silent_sink() -> Option<gst::Element> {
    gst::ElementFactory::make("fakesink")
        .property("sync", true)
        .build()
        .map_err(|error| tracing::warn!(%error, "couldn't make a silent sound sink"))
        .ok()
}

/// A device's id, the same on every run: its system's own id where
/// GStreamer gives one (macOS `unique-id`, Windows `device.id`, PipeWire
/// and PulseAudio node and device names), else its name.
///
/// Must match `media::audio_devices` in the operator, which lists the
/// devices the user picks from.
pub fn device_id(device: &gst::Device) -> String {
    const KEYS: [&str; 4] = ["unique-id", "device.id", "node.name", "device.name"];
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
    fn the_default_output_needs_no_device() {
        let output = AudioOutput::default();
        assert_eq!(output.route(), Route::Default);
        assert!(output.sink().is_none(), "playbin picks the default");
    }

    #[test]
    fn a_device_that_isnt_plugged_in_plays_nothing() {
        if gst::init().is_err() {
            return;
        }
        let mut output = AudioOutput::default();
        let (sender, found) = std::sync::mpsc::channel();
        output.choose(Some("no such device".into()), move || {
            let _ = sender.send(());
        });
        found
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the devices are listed");
        assert_eq!(output.route(), Route::Silent);
        let sink = output.sink().expect("a silent sink");
        assert_eq!(
            sink.factory().map(|factory| factory.name().to_string()),
            Some("fakesink".into())
        );
    }
}
