//! Settings → Media: the Bible translations' folder, and the YouVersion
//! API key's field (ADR-0022).

use crate::controller::Controller;
use crate::controller::media::folders::{folder_size, format_size, open_folder};
use crate::ui;
use slint::ComponentHandle;

impl Controller {
    /// Shows how much the translations' folder holds, and the key.
    pub fn show_scripture_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let bytes = database::scripture_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            let media = ui.global::<ui::MediaSettings>();
            media.set_scripture_size(format_size(bytes).into());
            media.set_youversion_key(self.youversion_key().into());
        }
    }

    /// Settings → Media → Open Scripture Folder.
    pub fn open_scripture_folder(&mut self) {
        open_folder(database::scripture_folder(), "scripture");
    }

    /// Settings → Media → Purge Scripture…: after asking, deletes every
    /// downloaded translation. Nothing uses them yet, so none is kept.
    pub fn purge_scripture(&mut self) {
        if self.scripture.current.is_some() {
            crate::controller::window::show_error(
                "Translations are downloading",
                "Wait until the downloads are done, then purge.",
            );
            return;
        }
        self.ask_to_purge(
            "Purge all translations?",
            "Every downloaded Bible translation is deleted. Download them again to use them.",
            Self::purge_scripture_now,
        );
    }

    /// Purges, once the user agreed.
    fn purge_scripture_now(&mut self) {
        let Ok(folder) = database::scripture_folder() else {
            return;
        };
        match std::fs::remove_dir_all(&folder) {
            Ok(()) => tracing::info!("purged the Bible translations"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => crate::controller::window::show_error(
                "Couldn't purge the translations",
                &error.to_string(),
            ),
        }
        self.show_scripture_settings();
    }
}
