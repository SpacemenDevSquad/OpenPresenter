//! Settings → Media: the pictures' folder (ADR-0009).

use crate::controller::Controller;
use crate::controller::media::folders::{folder_size, format_size, open_folder};
use crate::ui;
use slint::ComponentHandle;

impl Controller {
    /// Shows how much the pictures' folder holds.
    pub fn show_image_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let bytes = database::images_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            ui.global::<ui::MediaSettings>()
                .set_images_size(format_size(bytes).into());
        }
    }

    /// Settings → Media → Open Images Folder.
    pub fn open_image_folder(&mut self) {
        open_folder(database::images_folder(), "images");
    }

    /// Settings → Media → Purge Images…: after asking, deletes the
    /// pictures no library deck, prop, theme, screen or video poster uses
    /// and that the operator doesn't have open. Slides of saved playlists
    /// that used one show without it.
    pub fn purge_images(&mut self) {
        self.ask_to_purge(
            "Purge unused images?",
            "Images that no library deck and not the open playlist use are deleted. Saved \
             playlists that use one show without it.",
            Self::purge_images_now,
        );
    }

    /// Purges, once the user agreed.
    fn purge_images_now(&mut self) {
        let Some(database) = self.database() else {
            return;
        };
        match database.purge_pictures(&self.images_in_use()) {
            Ok(purged) => tracing::info!(images = purged.len(), "purged unused images"),
            Err(error) => {
                crate::controller::window::show_error(
                    "Couldn't purge the images",
                    &error.to_string(),
                );
            }
        }
        self.show_image_settings();
    }
}
