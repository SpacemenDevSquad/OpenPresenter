//! Settings → Images (ADR-0009): the pictures' folder.

use crate::controller::Controller;
use crate::controller::media::folders::{ask_to_purge, folder_size, format_size, open_folder};
use crate::ui;
use slint::ComponentHandle;

impl Controller {
    /// Shows how much the pictures' folder holds.
    pub fn show_image_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let bytes = database::images_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            ui.global::<ui::ImageSettings>()
                .set_folder_size(format_size(bytes).into());
        }
    }

    /// Settings → Images → Open Images Folder.
    pub fn open_image_folder(&mut self) {
        open_folder(database::images_folder(), "images");
    }

    /// Settings → Images → Purge Images…: after asking, deletes the
    /// pictures no library deck, prop, theme, screen or video poster uses
    /// and that the operator doesn't have open. Slides of saved playlists
    /// that used one show without it.
    pub fn purge_images(&mut self) {
        if !ask_to_purge(
            "Purge unused images?",
            "Images that no library deck and not the open playlist use are deleted. Saved \
             playlists that use one show without it.",
        ) {
            return;
        }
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
