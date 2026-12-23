//! Downloading translations in the background, one at a time, with a bar
//! of their own in the top bar (ADR-0022).

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;

impl Controller {
    /// Downloads `listing` once those before it are done. One already
    /// downloading or waiting isn't asked for again.
    pub(crate) fn queue_translation(&mut self, listing: scripture::Listing) {
        let scripture = &mut self.scripture;
        let asked = scripture
            .current
            .iter()
            .map(|(current, _)| current)
            .chain(&scripture.queue)
            .any(|known| known.id == listing.id);
        if asked {
            return;
        }
        scripture.queue.push_back(listing);
        scripture.total += 1;
        self.download_next();
        self.show_downloads();
    }

    /// Starts the next waiting translation, unless one is downloading.
    fn download_next(&mut self) {
        if self.scripture.current.is_some() {
            return;
        }
        let Some(listing) = self.scripture.queue.pop_front() else {
            self.scripture.done = 0;
            self.scripture.total = 0;
            return;
        };
        let folder = match database::scripture_folder() {
            Ok(folder) => folder,
            Err(error) => {
                // The rest would fail the same way.
                self.scripture.queue.clear();
                self.scripture.done = 0;
                self.scripture.total = 0;
                crate::controller::window::show_error(
                    "Couldn't download the translation",
                    &error.to_string(),
                );
                return;
            }
        };
        self.scripture.current = Some((listing.clone(), 0.0));
        let id = listing.id.clone();
        let spawned = std::thread::Builder::new()
            .name("download-translation".into())
            .spawn(move || {
                // Only whole percents are sent to the window.
                let mut sent = 0;
                let result = scripture::download_translation(&id, &folder, |done, total| {
                    let Some(total) = total.filter(|total| *total > 0) else {
                        return;
                    };
                    let percent = (done.min(total) * 100 / total) as u32;
                    if percent != sent {
                        sent = percent;
                        let _ = slint::invoke_from_event_loop(move || {
                            crate::controller::with_controller(|controller| {
                                controller.translation_progress(percent as f32 / 100.0);
                            });
                        });
                    }
                })
                .map_err(|error| super::problem("", &error));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.translation_downloaded(result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.translation_downloaded(Err(error.to_string()));
        }
    }

    /// How far the translation downloading now is.
    fn translation_progress(&mut self, progress: f32) {
        if let Some((_, current)) = &mut self.scripture.current {
            *current = progress;
        }
        self.show_downloads();
    }

    /// The translation downloading now is kept, or couldn't be (said).
    fn translation_downloaded(&mut self, result: Result<scripture::Translation, String>) {
        let Some((listing, _)) = self.scripture.current.take() else {
            return;
        };
        self.scripture.done += 1;
        match result {
            Ok(translation) => tracing::info!(id = translation.id, "downloaded a translation"),
            Err(error) => crate::controller::window::show_error(
                "Couldn't download the translation",
                &format!("{}: {error}", listing.name),
            ),
        }
        self.show_scripture_settings();
        self.download_next();
        self.show_downloads();
    }

    /// The top bar's downloads bar, and its hover text.
    fn show_downloads(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let status = ui.global::<ui::Status>();
        status.set_downloading(self.scripture.current.is_some());
        if let Some((listing, progress)) = &self.scripture.current {
            status.set_downloading_progress(*progress);
            status.set_downloading_details(
                download_details(
                    &listing.name,
                    *progress,
                    self.scripture.done,
                    self.scripture.total,
                )
                .into(),
            );
        }
    }
}

/// The downloads bar's hover text.
pub(crate) fn download_details(name: &str, progress: f32, done: usize, total: usize) -> String {
    format!(
        // Markdown (the tooltip's text): two spaces end a line.
        "Downloading {name}  \nProgress: {}%  \nDownloaded: {done} of {total} {}",
        (progress * 100.0).round() as u32,
        if total == 1 {
            "translation"
        } else {
            "translations"
        }
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/scripture/downloads.rs"]
mod tests;
