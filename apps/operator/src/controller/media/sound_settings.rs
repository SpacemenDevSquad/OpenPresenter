//! Settings → Media: the sounds' folder (ADR-0012).

use crate::controller::Controller;
use crate::controller::media::folders::{folder_size, format_size, open_folder};
use crate::ui;
use protocol::Command;
use slint::ComponentHandle;

impl Controller {
    /// Shows how much the sounds' folder holds.
    pub fn show_sound_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let bytes = database::sounds_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            ui.global::<ui::MediaSettings>()
                .set_sounds_size(format_size(bytes).into());
        }
    }

    /// Settings → Media → Open Sounds Folder.
    pub fn open_sound_folder(&mut self) {
        open_folder(database::sounds_folder(), "sounds");
    }

    /// Settings → Media → Purge Sounds… (ADR-0012): after asking, deletes
    /// the sounds no library deck, prop, theme or screen uses and that the
    /// operator doesn't have open or is converting. Sounds stay until then,
    /// like videos, since a saved playlist may still need one.
    pub fn purge_sounds(&mut self) {
        self.ask_to_purge(
            "Purge unused sounds?",
            "Sounds that no library deck and not the open playlist use are deleted. Saved \
             playlists that use one stay silent until it is added again.",
            Self::purge_sounds_now,
        );
    }

    /// Purges, once the user agreed.
    fn purge_sounds_now(&mut self) {
        let Some(database) = self.database() else {
            return;
        };
        let mut in_use =
            self.with_slides_in_use(|slides| model::media_used(slides.iter().copied()));
        in_use.extend(self.media_converting_now());
        let removed = match database.purge_sounds(&in_use) {
            Ok(removed) => removed,
            Err(error) => {
                crate::controller::window::show_error(
                    "Couldn't purge the sounds",
                    &error.to_string(),
                );
                return;
            }
        };
        if let Ok(folder) = database::media_folder() {
            for sound in &removed {
                match std::fs::remove_file(folder.join(&sound.file)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        tracing::warn!(%error, file = sound.file, "couldn't delete a sound")
                    }
                }
            }
        }
        tracing::info!(sounds = removed.len(), "purged unused sounds");
        for sound in removed {
            self.link.send(Command::MediaChanged { media: sound.id });
        }
        self.show_sound_settings();
    }
}
