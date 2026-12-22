//! Settings → Media: the Bible translations' folder and the YouVersion
//! Platform key (ADR-0022).

use crate::controller::Controller;
use crate::controller::media::folders::{ask_to_purge, folder_size, format_size, open_folder};
use crate::ui;
use slint::ComponentHandle;

/// Settings key: the YouVersion Platform key, as typed; empty for none.
const YOUVERSION_KEY_SETTING: &str = "scripture.youversion_key";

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

    /// The YouVersion Platform key, or empty.
    fn youversion_key(&self) -> String {
        self.database()
            .and_then(|database| database.setting(YOUVERSION_KEY_SETTING).ok().flatten())
            .unwrap_or_default()
    }

    /// The YouVersion API key field was left or Enter was pressed in it.
    /// Spaces around it are dropped; empty removes it.
    pub fn set_youversion_key_text(&mut self, text: &str) {
        let key = text.trim();
        if key != self.youversion_key() {
            self.save_setting(YOUVERSION_KEY_SETTING, key);
        }
        self.show_scripture_settings();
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
        if !ask_to_purge(
            "Purge all translations?",
            "Every downloaded Bible translation is deleted. Download them again to use them.",
        ) {
            return;
        }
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
