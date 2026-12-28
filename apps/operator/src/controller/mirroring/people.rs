//! The people editing one playlist (ADR-0024): each has a name and a
//! highlight color.

use slint::Color;

/// Highlight colors to choose from: far enough apart to tell people
/// apart, and light enough for dark initials.
pub(crate) const PALETTE: [Color; 8] = [
    Color::from_rgb_u8(0xF5, 0x9E, 0x0B),
    Color::from_rgb_u8(0x22, 0xC5, 0x5E),
    Color::from_rgb_u8(0x38, 0xBD, 0xF8),
    Color::from_rgb_u8(0xF4, 0x72, 0xB6),
    Color::from_rgb_u8(0xA7, 0x8B, 0xFA),
    Color::from_rgb_u8(0xF8, 0x71, 0x71),
    Color::from_rgb_u8(0x2D, 0xD4, 0xBF),
    Color::from_rgb_u8(0xFA, 0xCC, 0x15),
];

/// `color` as `#rrggbb`.
pub(crate) fn color_to_hex(color: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        color.red(),
        color.green(),
        color.blue()
    )
}

/// The color written as `#rrggbb`, or `None` if it isn't one.
pub(crate) fn color_from_hex(text: &str) -> Option<Color> {
    let digits = text.trim().strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some(Color::from_rgb_u8(channel(0)?, channel(2)?, channel(4)?))
}

/// `color` as `0xRRGGBB`, as it is sent.
pub(crate) fn color_to_number(color: Color) -> u32 {
    u32::from(color.red()) << 16 | u32::from(color.green()) << 8 | u32::from(color.blue())
}

/// The color sent as `0xRRGGBB`.
pub(crate) fn color_from_number(number: u32) -> Color {
    let [_, red, green, blue] = number.to_be_bytes();
    Color::from_rgb_u8(red, green, blue)
}

/// One or two letters for a person's face: the first letters of the first
/// two words of the name ("Sound Booth" → "SB"), or of the one word.
pub(crate) fn initials(name: &str) -> String {
    let mut letters = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|character| character.is_alphanumeric()));
    let first = letters.next();
    let second = letters.next();
    first
        .into_iter()
        .chain(second)
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/people.rs"]
mod tests;
