//! Settings → Deck: the slide size and fade time new decks start with
//! (ADR-0013), and how text imports make slides (ADR-0022). They're copied
//! into each deck when it is made (New Deck, imports), so changing them
//! later doesn't change existing decks.

use super::Controller;
use model::{DEFAULT_FADE_MS, MAX_FADE_MS, SlideSize};

/// Settings key: the default slide size, as "WIDTHxHEIGHT".
const SIZE_SETTING: &str = "deck.default_slide_size";

/// Settings key: the default fade time in milliseconds.
const FADE_SETTING: &str = "deck.default_fade_ms";

/// Settings key: the most lines a slide of an imported song section gets.
const LINES_SETTING: &str = "deck.lines_per_slide";

/// Settings key: whether imported songs start with a Title slide.
const TITLE_SLIDE_SETTING: &str = "deck.title_slide";

/// Lines per slide for text imports: the default and the allowed range.
const DEFAULT_LINES_PER_SLIDE: usize = 2;
pub(super) const MAX_LINES_PER_SLIDE: usize = 8;

/// What new decks start with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DeckDefaults {
    /// Slide size.
    pub slide_size: SlideSize,
    /// Fade time in milliseconds.
    pub fade_ms: u32,
    /// Text imports: the most lines per slide of a song section.
    pub lines_per_slide: usize,
    /// Text imports: start songs with a Title slide.
    pub title_slide: bool,
}

impl Default for DeckDefaults {
    fn default() -> Self {
        Self {
            slide_size: SlideSize::default(),
            fade_ms: DEFAULT_FADE_MS,
            lines_per_slide: DEFAULT_LINES_PER_SLIDE,
            title_slide: true,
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
            lines_per_slide: setting(LINES_SETTING)
                .and_then(|text| parse_lines(&text))
                .unwrap_or(DEFAULT_LINES_PER_SLIDE),
            title_slide: setting(TITLE_SLIDE_SETTING).is_none_or(|text| text != "false"),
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

    /// Settings → Deck: seconds were typed into the default fade time.
    /// Anything that isn't a number puts the field back.
    pub fn set_default_deck_fade(&mut self, text: &str) {
        if let Some(fade_ms) = parse_seconds(text) {
            self.save_setting(FADE_SETTING, &fade_ms.to_string());
        }
        self.show_deck_defaults();
    }

    /// Settings → Deck: lines per slide was typed (applied on Enter or when
    /// the field is left). Anything that isn't 1–8 puts the field back.
    pub fn set_default_lines_per_slide(&mut self, text: &str) {
        if let Some(lines) = parse_lines(text) {
            self.save_setting(LINES_SETTING, &lines.to_string());
        }
        self.show_deck_defaults();
    }

    /// Settings → Deck: the lines-per-slide arrows.
    pub fn step_default_lines_per_slide(&mut self, step: i32) {
        let lines = self.deck_defaults().lines_per_slide as i64 + i64::from(step);
        let lines = lines.clamp(1, MAX_LINES_PER_SLIDE as i64);
        self.save_setting(LINES_SETTING, &lines.to_string());
        self.show_deck_defaults();
    }

    /// Settings → Deck: "Title slide" was ticked or unticked.
    pub fn set_default_title_slide(&mut self, on: bool) {
        self.save_setting(TITLE_SLIDE_SETTING, if on { "true" } else { "false" });
        self.show_deck_defaults();
    }

    /// Shows the defaults on the Settings → Deck page.
    pub(super) fn show_deck_defaults(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let defaults = self.deck_defaults();
        ui.set_deck_default_size_index(preset_index(defaults.slide_size));
        ui.set_deck_default_fade(format_seconds(defaults.fade_ms).into());
        ui.set_deck_default_lines(defaults.lines_per_slide.to_string().into());
        ui.set_deck_default_title_slide(defaults.title_slide);
    }

    fn save_setting(&self, key: &str, value: &str) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(key, value)
        {
            tracing::warn!(%error, key, "could not save a setting");
        }
    }
}

/// A lines-per-slide setting: a whole number from 1 to 8.
fn parse_lines(text: &str) -> Option<usize> {
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|lines| (1..=MAX_LINES_PER_SLIDE).contains(lines))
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

/// A fade time typed in seconds ("1.5", "1,5", "1.5 s") as whole
/// milliseconds, rounded to tenths of a second and kept between 0 and the
/// maximum. `None` if it isn't a number.
pub(super) fn parse_seconds(text: &str) -> Option<u32> {
    let text = text.trim().trim_end_matches('s').trim().replace(',', ".");
    let seconds: f32 = text.parse().ok()?;
    if !seconds.is_finite() {
        return None;
    }
    if seconds <= 0.0 {
        return Some(0);
    }
    let tenths = (seconds * 10.0).round() as u32;
    Some((tenths * 100).min(MAX_FADE_MS))
}

/// Milliseconds as seconds for a text field: "0.5", "2", "1.5".
pub(super) fn format_seconds(milliseconds: u32) -> String {
    let tenths = (milliseconds + 50) / 100;
    if tenths.is_multiple_of(10) {
        format!("{}", tenths / 10)
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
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
    fn typed_fade_times_are_tenths_of_a_second_within_limits() {
        assert_eq!(parse_seconds("0.5"), Some(500));
        assert_eq!(parse_seconds(" 1,5 "), Some(1500));
        assert_eq!(parse_seconds("2 s"), Some(2000));
        assert_eq!(parse_seconds("0.34"), Some(300));
        assert_eq!(parse_seconds("-1"), Some(0));
        assert_eq!(parse_seconds("99"), Some(MAX_FADE_MS));
        assert_eq!(parse_seconds("fast"), None);
        assert_eq!(parse_seconds(""), None);
        assert_eq!(parse_seconds("NaN"), None);
    }

    #[test]
    fn fade_times_are_shown_in_seconds() {
        assert_eq!(format_seconds(500), "0.5");
        assert_eq!(format_seconds(2000), "2");
        assert_eq!(format_seconds(0), "0");
        assert_eq!(format_seconds(1500), "1.5");
    }

    #[test]
    fn lines_per_slide_is_one_to_eight() {
        assert_eq!(parse_lines("2"), Some(2));
        assert_eq!(parse_lines(" 8 "), Some(8));
        assert_eq!(parse_lines("0"), None);
        assert_eq!(parse_lines("9"), None);
        assert_eq!(parse_lines("two"), None);
    }
}
