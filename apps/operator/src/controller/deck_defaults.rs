//! Settings → Deck: the slide size and fade time new decks start with
//! (ADR-0013), and whether text imports start with a Title slide
//! (ADR-0022). How many lines go on an imported slide is set by the theme
//! chosen for the import (ADR-0027). They're copied
//! into each deck when it is made (New Deck, imports), so changing them
//! later doesn't change existing decks.

use super::Controller;
use model::{DEFAULT_FADE_MS, MAX_FADE_MS, SlideSize};

/// Settings key: the default slide size, as "WIDTHxHEIGHT".
const SIZE_SETTING: &str = "deck.default_slide_size";

/// Settings key: the default fade time in milliseconds.
const FADE_SETTING: &str = "deck.default_fade_ms";

/// Settings key: the app that draws PowerPoint slides ("powerpoint" or
/// "libreoffice", ADR-0031).
const POWERPOINT_ENGINE_SETTING: &str = "import.powerpoint_engine";

/// Settings key: whether imported songs start with a Title slide.
const TITLE_SLIDE_SETTING: &str = "deck.title_slide";

/// Lines per slide of a text import without a theme, and what a theme's
/// new import box starts with (ADR-0027).
pub(super) const DEFAULT_LINES_PER_SLIDE: usize = 2;

/// The most lines a theme's import box can hold.
pub(super) const MAX_LINES_PER_SLIDE: usize = 8;

/// What new decks start with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DeckDefaults {
    /// Slide size.
    pub slide_size: SlideSize,
    /// Fade time in milliseconds.
    pub fade_ms: u32,
    /// Text imports: start songs with a Title slide.
    pub title_slide: bool,
    /// PowerPoint imports: the app preferred for drawing the slides.
    pub powerpoint_engine: import_pptx::Engine,
}

impl Default for DeckDefaults {
    fn default() -> Self {
        Self {
            slide_size: SlideSize::default(),
            fade_ms: DEFAULT_FADE_MS,
            title_slide: true,
            powerpoint_engine: import_pptx::Engine::default(),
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
            title_slide: setting(TITLE_SLIDE_SETTING).is_none_or(|text| text != "false"),
            powerpoint_engine: match setting(POWERPOINT_ENGINE_SETTING).as_deref() {
                Some("libreoffice") => import_pptx::Engine::LibreOffice,
                _ => import_pptx::Engine::PowerPoint,
            },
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

    /// Settings → Deck: the app that draws PowerPoint slides was chosen
    /// (0 PowerPoint, 1 LibreOffice).
    ///
    /// Only an installed app can be chosen (ADR-0033): choosing one that
    /// isn't offers to install it, and the box goes back to what it was.
    pub fn set_powerpoint_engine(&mut self, index: i32) {
        // The entry's name, not its place: an app may have been installed
        // since the box was filled, which changes the list ("No target"
        // goes).
        let chosen = self.ui.upgrade().and_then(|ui| {
            use slint::Model;
            let name = ui
                .get_powerpoint_engines()
                .row_data(usize::try_from(index).ok()?)?;
            engine_named(&name)
        });
        let installed = installed_engines();
        if let Some(engine) = chosen {
            let is_installed = match engine {
                import_pptx::Engine::PowerPoint => installed.0,
                import_pptx::Engine::LibreOffice => installed.1,
            };
            if is_installed {
                let value = match engine {
                    import_pptx::Engine::PowerPoint => "powerpoint",
                    import_pptx::Engine::LibreOffice => "libreoffice",
                };
                self.save_setting(POWERPOINT_ENGINE_SETTING, value);
            } else {
                super::powerpoint::offer_install(engine);
            }
        }
        self.deck_settings_shown();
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
        ui.set_deck_default_title_slide(defaults.title_slide);
    }

    /// The Settings → Deck page opened: shows the PowerPoint apps in the
    /// Drawn by box, and which are installed. Looked up only then, never
    /// at startup (on Windows it runs a program).
    pub fn deck_settings_shown(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let installed = installed_engines();
        let (choices, shown) = engine_choices(installed, self.deck_defaults().powerpoint_engine);
        ui.set_powerpoint_engines(slint::ModelRc::new(slint::VecModel::from(
            choices
                .iter()
                .map(|choice| slint::SharedString::from(*choice))
                .collect::<Vec<_>>(),
        )));
        ui.set_powerpoint_engine(shown as i32);
        ui.set_powerpoint_engine_note(
            match installed {
                (true, true) => "Both are installed.",
                (true, false) => "LibreOffice isn't installed.",
                (false, true) => "PowerPoint isn't installed.",
                (false, false) => "Neither is installed: install one to import PowerPoint files.",
            }
            .into(),
        );
    }

    /// Saves a setting, logging a failure.
    pub(super) fn save_setting(&self, key: &str, value: &str) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(key, value)
        {
            tracing::warn!(%error, key, "could not save a setting");
        }
    }
}

/// Whether PowerPoint and LibreOffice are installed.
fn installed_engines() -> (bool, bool) {
    (
        import_pptx::Converter::installed(import_pptx::Engine::PowerPoint),
        import_pptx::Converter::installed(import_pptx::Engine::LibreOffice),
    )
}

/// What the Drawn by box lists, given which apps are installed
/// (PowerPoint, LibreOffice), and which entry it shows (ADR-0033). With
/// neither, "No target" is shown first (choosing an app offers to install
/// it). Otherwise it shows the preferred app if installed, else the other.
fn engine_choices(
    (powerpoint, libre_office): (bool, bool),
    preferred: import_pptx::Engine,
) -> (Vec<&'static str>, usize) {
    if !powerpoint && !libre_office {
        return (vec!["No target", "PowerPoint", "LibreOffice"], 0);
    }
    let libre_office_shown = match preferred {
        import_pptx::Engine::LibreOffice => libre_office,
        import_pptx::Engine::PowerPoint => !powerpoint,
    };
    (
        vec!["PowerPoint", "LibreOffice"],
        usize::from(libre_office_shown),
    )
}

/// The app an entry of the Drawn by box names ([`engine_choices`]);
/// `None` for "No target".
fn engine_named(name: &str) -> Option<import_pptx::Engine> {
    match name {
        "PowerPoint" => Some(import_pptx::Engine::PowerPoint),
        "LibreOffice" => Some(import_pptx::Engine::LibreOffice),
        _ => None,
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
    fn only_installed_apps_are_shown_and_no_target_without_any() {
        use import_pptx::Engine::{LibreOffice, PowerPoint};
        // Both: the preferred one.
        assert_eq!(
            engine_choices((true, true), LibreOffice),
            (vec!["PowerPoint", "LibreOffice"], 1)
        );
        assert_eq!(engine_choices((true, true), PowerPoint).1, 0);
        // The preferred one isn't installed: the other is shown.
        assert_eq!(engine_choices((true, false), LibreOffice).1, 0);
        assert_eq!(engine_choices((false, true), PowerPoint).1, 1);
        // Neither: "No target".
        assert_eq!(
            engine_choices((false, false), PowerPoint),
            (vec!["No target", "PowerPoint", "LibreOffice"], 0)
        );
        // By name: the same whichever list showed them.
        for installed in [(true, true), (true, false), (false, true), (false, false)] {
            let (choices, _) = engine_choices(installed, PowerPoint);
            let apps: Vec<_> = choices
                .iter()
                .filter_map(|name| engine_named(name))
                .collect();
            assert_eq!(apps, [PowerPoint, LibreOffice], "{installed:?}");
        }
        assert_eq!(engine_named("No target"), None, "No target isn't an app");
    }
}
