//! Settings → Deck → CCLI license #: the church's CCLI license number,
//! the last line of Song info text boxes (ADR-0010).

use crate::controller::Controller;
use crate::ui;
use protocol::Command;
use slint::ComponentHandle;

/// Settings key: the license number's digits; empty or missing for none.
const CCLI_LICENSE_SETTING: &str = "deck.ccli_license";

impl Controller {
    /// The church's CCLI license number, if one was typed.
    pub(crate) fn ccli_license(&self) -> Option<u32> {
        self.database()
            .and_then(|database| database.setting(CCLI_LICENSE_SETTING).ok().flatten())
            .and_then(|digits| digits.parse().ok())
    }

    /// The CCLI license field was left or Enter was pressed in it. Empty
    /// clears the number; anything that isn't a number puts the field back.
    pub fn set_ccli_license_text(&mut self, text: &str) {
        if let Some(number) = parse_license(text) {
            let digits = number.map(|number| number.to_string()).unwrap_or_default();
            self.save_setting(CCLI_LICENSE_SETTING, &digits);
            self.send_ccli_license();
            self.playlist_changed_for_remotes();
        }
        self.show_ccli_license();
    }

    /// Tells the output engine the license number (after connecting, and
    /// when it changes).
    pub(crate) fn send_ccli_license(&self) {
        self.link.send(Command::SetCcliLicense {
            number: self.ccli_license(),
        });
    }

    /// Shows the number in its field.
    pub(crate) fn show_ccli_license(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let text = self
                .ccli_license()
                .map(|number| number.to_string())
                .unwrap_or_default();
            ui.global::<ui::DeckSettings>()
                .set_ccli_license(text.into());
        }
    }
}

/// A typed license number: `Some(None)` for an empty field, `Some(number)`
/// for digits (spaces and a leading "#" are allowed), `None` for anything
/// else.
pub(crate) fn parse_license(text: &str) -> Option<Option<u32>> {
    let digits: String = text
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    if digits.is_empty() {
        return Some(None);
    }
    if !digits.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().map(Some)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/ccli_license.rs"]
mod tests;
