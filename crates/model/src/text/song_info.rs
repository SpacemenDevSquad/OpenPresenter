//! A text box showing the live song's CCLI details (ADR-0010): its
//! author, copyright and CCLI song number, and the church's CCLI license
//! number, one to a line.

use crate::library::DeckInfo;
use crate::presentation::Presentation;

impl DeckInfo {
    /// The lines a Song info text box shows (ADR-0010): the author,
    /// "© " and the copyright, "CCLI Song # " and the number, and, with a
    /// `license`, "CCLI License # " and it. Missing ones are left out; a
    /// deck with no details shows nothing, not even the license.
    pub fn shown_lines(&self, license: Option<u32>) -> String {
        if self.is_empty() {
            return String::new();
        }
        let author = self.author.trim();
        let copyright = self.copyright.trim();
        [
            (!author.is_empty()).then(|| author.to_string()),
            (!copyright.is_empty()).then(|| format!("© {copyright}")),
            self.ccli_number
                .map(|number| format!("CCLI Song # {number}")),
            license.map(|number| format!("CCLI License # {number}")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
    }
}

impl Presentation {
    /// What a Song info text box shows while slide `index` (in running
    /// order) is live: its deck's [`DeckInfo::shown_lines`]. Empty when no
    /// such slide.
    pub fn song_info_at(&self, index: usize, license: Option<u32>) -> String {
        self.slides_with_decks()
            .nth(index)
            .map(|(_, deck)| deck.info.shown_lines(license))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/song_info.rs"]
mod tests;
