//! Fonts and how text looks.

use crate::convert::element::color_of;
use crate::proto;
use crate::rtf::document::RunStyle;
use model::{Color, SlideSize, TextStyle};

/// The style of a run of text: what the RTF says, else the box's
/// attributes, else OpenPresenter's defaults.
pub(crate) fn text_style(
    run: &RunStyle,
    attributes: Option<&proto::text::Attributes>,
    opacity: f64,
    source: SlideSize,
) -> TextStyle {
    let mut style = TextStyle::default_for(source);
    let font = attributes.and_then(|attributes| attributes.font.as_ref());
    let (family, weight, italic) = font_of(run.font.as_deref(), font);
    if let Some(family) = family {
        style.font_family = family;
    }
    style.weight = if run.bold { weight.max(700) } else { weight };
    style.italic = italic || run.italic;
    if let Some(size) = run
        .size
        .or_else(|| font.map(|font| font.size).filter(|size| *size > 0.0))
    {
        style.font_size = (size.round() as u32).max(1);
    }
    style.underline = run.underline;
    style.strikethrough = run.strikethrough;
    let fill = attributes.and_then(|attributes| attributes.text_solid_fill.as_ref());
    style.color = match (run.color, fill) {
        (Some([red, green, blue]), fill) => {
            let alpha = fill.map_or(1.0, |fill| f64::from(fill.alpha).clamp(0.0, 1.0));
            Color::rgba(red, green, blue, ((alpha * opacity) * 255.0).round() as u8)
        }
        (None, Some(fill)) => color_of(fill, opacity),
        (None, None) => Color::WHITE,
    };
    style
}

/// The family, weight and italic of a font named `postscript_name` in the
/// RTF, using ProPresenter's own font record when it is the same font.
pub(crate) fn font_of(
    postscript_name: Option<&str>,
    font: Option<&proto::text::Font>,
) -> (Option<String>, u16, bool) {
    if let Some(font) = font.filter(|font| {
        !font.family.trim().is_empty()
            && postscript_name.is_none_or(|name| name.eq_ignore_ascii_case(&font.name))
    }) {
        let face = font.face.as_str();
        let weight = weight_of(face).max(if font.bold { 700 } else { 0 });
        let italic = font.italic || is_italic(face);
        return (Some(font.family.trim().to_string()), weight, italic);
    }
    let Some(name) = postscript_name.filter(|name| !name.trim().is_empty()) else {
        return (None, 400, false);
    };
    let (family, face) = name.split_once('-').unwrap_or((name, ""));
    (Some(family_of(family)), weight_of(face), is_italic(face))
}

/// A family name from the family part of a PostScript name:
/// "HelveticaNeue" → "Helvetica Neue", "TimesNewRomanPSMT" → "Times New
/// Roman", "ArialMT" → "Arial".
pub(crate) fn family_of(postscript_family: &str) -> String {
    let trimmed = postscript_family
        .strip_suffix("PSMT")
        .or_else(|| postscript_family.strip_suffix("MT"))
        .unwrap_or(postscript_family);
    let mut family = String::new();
    let mut previous: Option<char> = None;
    for c in trimmed.chars() {
        // A space before a capital that follows a small letter.
        if c.is_uppercase() && previous.is_some_and(char::is_lowercase) {
            family.push(' ');
        }
        family.push(c);
        previous = Some(c);
    }
    family
}

/// A font weight from a face name such as "Bold", "SemiboldItalic" or
/// "Light".
pub(crate) fn weight_of(face: &str) -> u16 {
    let face = face.to_lowercase().replace([' ', '-', '_'], "");
    // Longest names first, so "semibold" isn't read as "bold".
    const WEIGHTS: [(&str, u16); 16] = [
        ("extralight", 200),
        ("ultralight", 200),
        ("extrabold", 800),
        ("ultrabold", 800),
        ("semibold", 600),
        ("demibold", 600),
        ("hairline", 100),
        ("medium", 500),
        ("heavy", 800),
        ("black", 900),
        ("light", 300),
        ("thin", 100),
        ("bold", 700),
        ("book", 400),
        ("regular", 400),
        ("roman", 400),
    ];
    WEIGHTS
        .iter()
        .find(|(name, _)| face.contains(name))
        .map_or(400, |(_, weight)| *weight)
}

fn is_italic(face: &str) -> bool {
    let face = face.to_lowercase();
    face.contains("italic") || face.contains("oblique")
}
