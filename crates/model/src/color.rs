//! Colors.

use serde::{Deserialize, Serialize};

/// A color with opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    /// Red, 0–255.
    pub red: u8,
    /// Green, 0–255.
    pub green: u8,
    /// Blue, 0–255.
    pub blue: u8,
    /// Opacity, 0 (invisible) to 255 (solid).
    pub alpha: u8,
}

impl Color {
    /// Solid white, the default text color.
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);
    /// Solid black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    /// A solid color from its red, green and blue parts.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, 0xFF)
    }

    /// A color from its red, green, blue and opacity parts.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Fully transparent: no color at all.
    pub const fn transparent() -> Self {
        Self::rgba(0, 0, 0, 0)
    }

    /// Solid white (a function, for serde defaults).
    pub const fn white() -> Self {
        Self::WHITE
    }

    /// The color as `#RRGGBB`, or `#RRGGBBAA` when it isn't solid.
    pub fn to_hex(self) -> String {
        let rgb = format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue);
        if self.alpha == 0xFF {
            rgb
        } else {
            format!("{rgb}{:02X}", self.alpha)
        }
    }

    /// Reads `#RRGGBB` or `#RRGGBBAA` (the `#` is optional, any capitals,
    /// spaces around it allowed). `None` for anything else.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().trim_start_matches('#');
        if !matches!(digits.len(), 6 | 8) || !digits.chars().all(|digit| digit.is_ascii_hexdigit())
        {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        let alpha = if digits.len() == 8 { part(6)? } else { 0xFF };
        Some(Self::rgba(part(0)?, part(2)?, part(4)?, alpha))
    }
}

#[cfg(test)]
#[path = "../tests/unit/color.rs"]
mod tests;
