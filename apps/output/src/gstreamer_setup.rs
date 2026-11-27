//! Starting GStreamer, with the plugins bundled in an installed app
//! (ADR-0084).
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
use std::path::PathBuf;
use std::sync::Once;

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
