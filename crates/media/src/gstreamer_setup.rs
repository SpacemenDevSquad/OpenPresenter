//! Starting GStreamer, with the plugins bundled in an installed app
//! (ADR-0017).
//!
//! Installed, OpenPresenter carries only the GStreamer plugins it uses, in
//! a folder of its own: `Frameworks/GStreamer/lib/gstreamer-1.0` in the
//! macOS app, and `lib/gstreamer-1.0` beside the `bin` folder on Windows
//! and in the Linux AppImage. That folder is added once, the first time
//! GStreamer starts. Run from a build folder, there is none, and the
//! computer's own GStreamer is used.
//!
//! Shared by the operator (through this crate) and the output engine.

use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once, PoisonError};

/// GStreamer's device providers are shared by the whole program. Lists of
/// devices, and the watcher of sound devices, start and stop them holding
/// this, so two never do at once.
static DEVICE_MONITORS: Mutex<()> = Mutex::new(());

/// Starts GStreamer (again is fine), with the bundled plugins if there are
/// any.
pub fn init() -> Result<(), gst::glib::Error> {
    gst::init()?;
    static BUNDLED: Once = Once::new();
    BUNDLED.call_once(|| {
        if let Some(folder) = bundled_plugins() {
            let added = gst::Registry::get().scan_path(&folder);
            tracing::info!(folder = %folder.display(), added, "bundled GStreamer plugins");
        }
    });
    Ok(())
}

/// The bundled plugins' folder, if this is an installed app.
fn bundled_plugins() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    [
        folder.join("../Frameworks/GStreamer/lib/gstreamer-1.0"),
        folder.join("../lib/gstreamer-1.0"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir())
}

/// Held while device providers start or stop (see [`DEVICE_MONITORS`]).
pub fn monitor_lock() -> MutexGuard<'static, ()> {
    // Nothing is guarded but the order: a panic elsewhere changes nothing.
    DEVICE_MONITORS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The devices of `class` (such as `Audio/Sink`) plugged in now. Takes 40
/// to 150 ms: never on the window thread.
///
/// It starts the device providers itself rather than through a
/// `DeviceMonitor`: since GStreamer 1.28 a monitor starts its providers on
/// a thread of its own, and stopping it while that thread runs frees part
/// of its list twice when a provider fails to start (no PulseAudio server,
/// as on Linux CI), which crashed. A provider's own start waits until it is
/// done, on every version.
pub fn devices_of(class: &str) -> Result<Vec<gst::Device>, gst::glib::BoolError> {
    let _one_at_a_time = monitor_lock();
    let started = start_providers(class)?;
    let mut devices = Vec::new();
    for provider in &started {
        devices.extend(
            provider
                .devices()
                .into_iter()
                .filter(|device| device.has_classes(class)),
        );
        provider.stop();
    }
    Ok(devices)
}

/// Starts the device providers of `class`, as a `DeviceMonitor` would but
/// waiting for each (see [`devices_of`]), and keeps those whose devices a
/// monitor would show: one can stand in for others (PipeWire for
/// PulseAudio and ALSA). Each must be stopped, holding [`monitor_lock`].
/// Call it holding [`monitor_lock`].
pub fn start_providers(class: &str) -> Result<Vec<gst::DeviceProvider>, gst::glib::BoolError> {
    let started: Vec<gst::DeviceProvider> = gst::DeviceProviderFactory::factories(gst::Rank::NONE)
        .into_iter()
        .filter(|factory| factory.has_classes(Some(class)))
        .filter_map(|factory| factory.get())
        .filter(|provider| provider.start().is_ok())
        .collect();
    if started.is_empty() {
        return Err(gst::glib::bool_error!(
            "no device provider for {class} started"
        ));
    }
    let hidden: Vec<gst::glib::GString> = started
        .iter()
        .flat_map(|provider| provider.hidden_providers())
        .collect();
    let (shown, stand_ins): (Vec<_>, Vec<_>) = started.into_iter().partition(|provider| {
        provider
            .factory()
            .is_none_or(|factory| !hidden.iter().any(|name| *name == factory.name()))
    });
    for provider in stand_ins {
        provider.stop();
    }
    Ok(shown)
}

/// A device's id, the same on every run: its system's own id where
/// GStreamer gives one (macOS `unique-id`, and `avf.unique_id` for
/// cameras, ADR-0013; Windows `device.id`, PipeWire
/// and PulseAudio node and device names), else its name.
///
/// Saved by the operator and looked for by the output engine.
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

/// The device of `class` whose id is `id`, if it is plugged in.
pub fn find_device(class: &str, id: &str) -> Result<Option<gst::Device>, gst::glib::BoolError> {
    Ok(devices_of(class)?
        .into_iter()
        .find(|device| device_id(device) == id))
}

#[cfg(test)]
#[path = "../tests/unit/gstreamer_setup.rs"]
mod tests;
