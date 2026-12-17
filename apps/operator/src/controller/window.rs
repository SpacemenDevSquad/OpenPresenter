//! The window, links and error messages.

use crate::controller::Controller;
use crate::controller::files::powerpoint;
use slint::ComponentHandle;

impl Controller {
    /// Brings the window to the front, for a file opened from the system or
    /// a second copy started.
    pub fn bring_to_front(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let window = ui.window();
            window.set_minimized(false);
            if let Err(error) = window.show() {
                tracing::warn!(%error, "couldn't bring the window to the front");
            }
        }
    }

    /// A link on Settings → Credits was clicked (ADR-0016): it opens in
    /// the browser.
    pub fn open_web_link(&self, url: &str) {
        if let Err(error) = powerpoint::open_link(url) {
            show_error("Couldn't open the link", &error.to_string());
        }
    }
}

pub(crate) fn show_error(title: &str, message: &str) {
    tracing::error!(%message, "{title}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
