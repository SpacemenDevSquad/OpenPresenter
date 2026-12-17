//! What new slides start with.

/// The font used when none is chosen. It is bundled with the app, so it is
/// always available (ADR-0005).
pub const DEFAULT_FONT_FAMILY: &str = "Noto Sans";

/// How long the fade into a slide takes when its deck doesn't set one,
/// in milliseconds.
pub const DEFAULT_FADE_MS: u32 = 500;

/// The longest fade a deck can set, in milliseconds.
pub const MAX_FADE_MS: u32 = 10_000;

/// Empty space kept around a new full-slide text box, as a fraction of the
/// slide's width (left and right) and height (top and bottom).
pub(crate) const DEFAULT_MARGIN_FRACTION: f64 = 0.05;

/// Font size of a new text box, as a fraction of the slide height. With
/// shrink to fit on, longer text is drawn smaller.
pub(crate) const DEFAULT_FONT_FRACTION: f64 = 0.10;
