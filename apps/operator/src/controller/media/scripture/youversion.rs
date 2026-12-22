//! The YouVersion Platform key in Settings → Media (ADR-0022). Each church
//! uses its own: YouVersion's agreement says a key stays confidential.

use crate::controller::Controller;

/// Settings key: the YouVersion API key, as typed; empty for none.
const YOUVERSION_KEY_SETTING: &str = "scripture.youversion_key";

/// Where people get a key.
pub(crate) const YOUVERSION_KEY_PAGE: &str = "https://platform.youversion.com/platform/apps";

impl Controller {
    /// The YouVersion API key, or empty.
    pub(crate) fn youversion_key(&self) -> String {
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

    /// Settings → Media → Get a Key…: YouVersion's page for making one.
    pub fn open_youversion_key_page(&mut self) {
        self.open_web_link(YOUVERSION_KEY_PAGE);
    }
}
