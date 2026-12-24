//! The top bar's downloads bar, shared by what OpenPresenter downloads in
//! the background: Bible translations (ADR-0022) and the Web Remote
//! (ADR-0023).

use crate::controller::Controller;
use crate::controller::media::scripture::downloads::download_details;
use crate::ui;
use slint::ComponentHandle;

impl Controller {
    /// Shows the downloads bar while anything downloads: the first one's
    /// progress, and every one's details on hover.
    pub(crate) fn show_downloads(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let translation = self.scripture.current.as_ref().map(|(listing, progress)| {
            let details = download_details(
                &listing.name,
                *progress,
                self.scripture.done,
                self.scripture.total,
            );
            (*progress, details)
        });
        let web_remote = self
            .web_remote_progress()
            .map(|progress| (progress, web_remote_details(progress)));
        let status = ui.global::<ui::Status>();
        match bar(translation.into_iter().chain(web_remote)) {
            Some((progress, details)) => {
                status.set_downloading(true);
                status.set_downloading_progress(progress);
                status.set_downloading_details(details.into());
            }
            None => status.set_downloading(false),
        }
    }
}

/// The bar for what is downloading: the first one's progress, and all
/// their details one after another; `None` when nothing is.
pub(crate) fn bar(downloads: impl Iterator<Item = (f32, String)>) -> Option<(f32, String)> {
    let downloads: Vec<(f32, String)> = downloads.collect();
    let progress = downloads.first()?.0;
    let details: Vec<&str> = downloads
        .iter()
        .map(|(_, details)| details.as_str())
        .collect();
    // Markdown (the tooltip's text): a blank line between them.
    Some((progress, details.join("\n\n")))
}

/// The downloads bar's hover text for the Web Remote.
pub(crate) fn web_remote_details(progress: f32) -> String {
    format!(
        // Markdown (the tooltip's text): two spaces end a line.
        "Downloading the Web Remote  \nProgress: {}%",
        (progress * 100.0).round() as u32
    )
}

#[cfg(test)]
#[path = "../../tests/unit/controller/downloads.rs"]
mod tests;
