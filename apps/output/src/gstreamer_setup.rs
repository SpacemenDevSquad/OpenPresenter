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
//! The output engine and the `media` crate each have this module (they
//! share no GStreamer code); keep the two the same.

use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once, PoisonError};

/// GStreamer's device providers are shared by every device monitor in the
/// program, and starting or stopping two monitors at once on different
/// threads can free a provider twice: a crash seen on Linux, with
/// PulseAudio and PipeWire. Every monitor starts and stops holding this.
static DEVICE_MONITORS: Mutex<()> = Mutex::new(());

/// Starts GStreamer (again is fine), with the bundled plugins if there are
/// any.
pub(crate) fn init() -> Result<(), gst::glib::Error> {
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

/// Held while a device monitor starts or stops (see [`DEVICE_MONITORS`]).
pub(crate) fn monitor_lock() -> MutexGuard<'static, ()> {
    // Nothing is guarded but the order: a panic elsewhere changes nothing.
    DEVICE_MONITORS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The devices of `class` (such as `Audio/Sink`) plugged in now. Takes 40
/// to 150 ms: never on the window thread.
pub(crate) fn devices_of(class: &str) -> Result<Vec<gst::Device>, gst::glib::BoolError> {
    let _one_at_a_time = monitor_lock();
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    monitor.start()?;
    let devices = monitor.devices().into_iter().collect();
    monitor.stop();
    Ok(devices)
}

#[cfg(test)]
#[path = "../tests/unit/gstreamer_setup.rs"]
mod tests;
