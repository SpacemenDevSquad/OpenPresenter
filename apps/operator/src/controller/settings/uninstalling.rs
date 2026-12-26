//! Settings → Maintenance → Uninstall (ADR-0017): asks whether to keep the
//! library, settings and logs, quits as any quit does (asking about
//! unsaved work), and leaves the removing to a helper that waits for
//! OpenPresenter to end.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::messages::{self, Answer, Level, Message, three, two};
use ::updates::UpdateError;
use ::updates::uninstall::Uninstaller;
use std::path::PathBuf;

impl Controller {
    /// The Uninstall… button.
    pub fn uninstall(&mut self) {
        let uninstaller = match ::updates::uninstall::find() {
            Ok(uninstaller) => uninstaller,
            Err(UpdateError::NotInstalled) => {
                return messages::tell(
                    Level::Information,
                    "Not installed",
                    "Only an installed OpenPresenter can uninstall itself.",
                );
            }
            Err(error) => return show_error("Couldn't uninstall", &error.to_string()),
        };
        let message = Message::new(
            Level::Warning,
            "Uninstall OpenPresenter?",
            "OpenPresenter will quit and remove itself. Keep your library, settings and logs?",
        )
        .with_buttons(three("Keep Them", "Remove Everything", "Cancel"));
        self.ask(message, move |controller, answer| match answer {
            Answer::First => controller.uninstall_now(uninstaller, Removal::default()),
            Answer::Second => controller.confirm_removing_everything(uninstaller),
            Answer::Third => {}
        });
    }

    /// Deleting the library can't be undone: asked once more.
    fn confirm_removing_everything(&mut self, uninstaller: Uninstaller) {
        let library = database::Place::here()
            .map(|place| place.folder().display().to_string())
            .unwrap_or_default();
        let message = Message::new(
            Level::Warning,
            "Remove the library too?",
            format!(
                "Your songs, decks, media, settings and logs will be deleted from {library}. \
                 This can't be undone."
            ),
        )
        .with_buttons(two("Remove Everything", "Cancel"));
        self.ask(message, move |controller, answer| {
            if answer == Answer::First {
                controller.uninstall_now(uninstaller, Removal::everything());
            }
        });
    }

    fn uninstall_now(&mut self, uninstaller: Uninstaller, removal: Removal) {
        self.quit_now(move |controller, quit| {
            if !quit {
                return;
            }
            if let Err(error) =
                uninstaller.remove_after_exit(&removal.remove, &removal.remove_if_empty)
            {
                tracing::error!(%error, "couldn't start uninstalling");
                show_error("Couldn't uninstall", &error.to_string());
            } else {
                tracing::info!(everything = !removal.remove.is_empty(), "uninstalling");
                // Nothing may put the app back: no waiting update, no
                // start after a library change.
                controller.update_state.ready = None;
                controller.update_state.restart = false;
                controller.library_work.restart = false;
            }
            let _ = slint::quit_event_loop();
        });
    }
}

/// What is deleted besides the app.
#[derive(Debug, Default)]
struct Removal {
    remove: Vec<PathBuf>,
    remove_if_empty: Vec<PathBuf>,
}

impl Removal {
    /// The library and settings (their own files only), the logs, and
    /// downloaded updates. Backups in a folder the user chose stay.
    fn everything() -> Self {
        let mut removal = Self::default();
        if let Ok(place) = database::Place::here() {
            let own = place.own_files();
            removal.remove = own.remove;
            removal.remove_if_empty = own.remove_if_empty;
        }
        for folder in [logs::folder(), ::updates::download_folder()]
            .into_iter()
            .flatten()
        {
            // The logs and downloads have a folder of OpenPresenter's own
            // around them on some systems: it goes too, once empty.
            if let Some(parent) = folder.parent().filter(|parent| {
                parent
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("openpresenter"))
            }) {
                removal.remove_if_empty.push(parent.to_path_buf());
            }
            removal.remove.push(folder);
        }
        removal
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/uninstalling.rs"]
mod tests;
