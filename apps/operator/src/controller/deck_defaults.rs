//! Settings → Deck: the slide size and fade time new decks start with
//! (ADR-0013). They're copied into each deck when it is made (New Deck,
//! Import Text), so changing them later doesn't change existing decks.

use super::Controller;
use model::{DEFAULT_FADE_MS, MAX_FADE_MS, SlideSize};

/// Settings key: the default slide size, as "WIDTHxHEIGHT".
const SIZE_SETTING: &str = "deck.default_slide_size";

/// Settings key: the default fade time in milliseconds.
const FADE_SETTING: &str = "deck.default_fade_ms";

/// What new decks start with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DeckDefaults {
    /// Slide size.
    pub slide_size: SlideSize,
    /// Fade time in milliseconds.
    pub fade_ms: u32,
}

impl Default for DeckDefaults {
    fn default() -> Self {
        Self {
            slide_size: SlideSize::default(),
            fade_ms: DEFAULT_FADE_MS,
        }
    }
}

impl Controller {
    /// The defaults for new decks, from the settings (or the built-in ones).
    pub(super) fn deck_defaults(&self) -> DeckDefaults {
        let Some(database) = self.database() else {
            return DeckDefaults::default();
        };
        let setting = |key| database.setting(key).ok().flatten();
        DeckDefaults {
            slide_size: setting(SIZE_SETTING)
                .and_then(|text| parse_size(&text))
                .unwrap_or_default(),
            fade_ms: setting(FADE_SETTING)
                .and_then(|text| text.parse().ok())
                .map_or(DEFAULT_FADE_MS, |fade: u32| fade.min(MAX_FADE_MS)),
        }
    }

    /// Settings → Deck: a default slide size was chosen
    /// ([`SlideSize::PRESETS`] index).
    pub fn set_default_deck_size(&mut self, preset: usize) {
        if let Some((_, size)) = SlideSize::PRESETS.get(preset) {
            self.save_setting(SIZE_SETTING, &format!("{}x{}", size.width, size.height));
        }
        self.show_deck_defaults();
    }

    /// Settings → Deck: the default fade time changed (seconds).
    pub fn set_default_deck_fade(&mut self, seconds: f32) {
        let fade_ms = seconds_to_ms(seconds);
        self.save_setting(FADE_SETTING, &fade_ms.to_string());
        self.show_deck_defaults();
    }

    /// Shows the defaults on the Settings → Deck page.
    pub(super) fn show_deck_defaults(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let defaults = self.deck_defaults();
        ui.set_deck_default_size_index(preset_index(defaults.slide_size));
        ui.set_deck_default_fade(defaults.fade_ms as f32 / 1000.0);
    }

    fn save_setting(&self, key: &str, value: &str) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(key, value)
        {
            tracing::warn!(%error, key, "could not save a setting");
        }
    }
}

/// "1920x1080" → 1920 × 1080.
fn parse_size(text: &str) -> Option<SlideSize> {
    let (width, height) = text.split_once('x')?;
    let size = SlideSize {
        width: width.trim().parse().ok()?,
        height: height.trim().parse().ok()?,
    };
    (size.width > 0 && size.height > 0).then_some(size)
}

/// Where `size` is in [`SlideSize::PRESETS`], or -1.
pub(super) fn preset_index(size: SlideSize) -> i32 {
    SlideSize::PRESETS
        .iter()
        .position(|(_, preset)| *preset == size)
        .map_or(-1, |index| index as i32)
}

/// A fade time from the UI (seconds, any number) as whole milliseconds,
/// rounded to tenths of a second and kept between 0 and the maximum.
pub(super) fn seconds_to_ms(seconds: f32) -> u32 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let tenths = (seconds * 10.0).round() as u32;
    (tenths * 100).min(MAX_FADE_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_read_from_settings_text() {
        assert_eq!(parse_size("1440x1080"), Some(SlideSize::STANDARD));
        assert_eq!(parse_size(" 1920 x 1200 "), Some(SlideSize::WIDE));
        assert_eq!(parse_size("0x1080"), None);
        assert_eq!(parse_size("wide"), None);
        assert_eq!(preset_index(SlideSize::STANDARD), 2);
        assert_eq!(
            preset_index(SlideSize {
                width: 1,
                height: 1
            }),
            -1
        );
    }

    #[test]
    fn fade_times_are_tenths_of_a_second_within_limits() {
        assert_eq!(seconds_to_ms(0.5), 500);
        assert_eq!(seconds_to_ms(0.34), 300);
        assert_eq!(seconds_to_ms(-1.0), 0);
        assert_eq!(seconds_to_ms(f32::NAN), 0);
        assert_eq!(seconds_to_ms(99.0), MAX_FADE_MS);
    }
}
