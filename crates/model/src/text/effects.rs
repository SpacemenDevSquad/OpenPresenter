//! What is drawn around letters: an outline and a shadow (ADR-0005).

use crate::color::Color;
use crate::gradient::Gradient;
use serde::{Deserialize, Serialize};

/// The line around every letter of a text box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LetterOutline {
    /// How far it reaches out from the letters, in slide pixels; 0 for no
    /// outline. The letters themselves keep their shape.
    pub width: u32,
    /// Its color.
    pub color: Color,
}

impl Default for LetterOutline {
    fn default() -> Self {
        Self {
            width: 0,
            color: Color::BLACK,
        }
    }
}

impl LetterOutline {
    /// Whether there is anything to draw.
    pub fn shows(&self) -> bool {
        self.width > 0 && self.color.alpha > 0
    }
}

/// The shadow behind a text box's letters (and their outline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextShadow {
    /// On. Off, the rest is kept for when it is turned on again.
    pub on: bool,
    /// Its color, with how see-through it is.
    pub color: Color,
    /// Makes the color a gradient; `None` for one color.
    pub gradient: Option<Gradient>,
    /// How far its soft edge reaches, in slide pixels; 0 is sharp.
    pub blur: u32,
    /// How far it is from the letters, in slide pixels.
    pub distance: u32,
    /// Which way it falls, in whole degrees clockwise (0 to 359): 0 is to
    /// the right, 90 down.
    pub angle: i32,
}

impl Default for TextShadow {
    /// Off; turned on, soft and black, falling down to the right.
    fn default() -> Self {
        Self {
            on: false,
            color: Color::rgba(0, 0, 0, 0xC0),
            gradient: None,
            blur: 8,
            distance: 8,
            angle: 45,
        }
    }
}

impl TextShadow {
    /// Whether there is anything to draw.
    pub fn shows(&self) -> bool {
        self.on
            && (self.color.alpha > 0
                || self.gradient.is_some_and(|gradient| gradient.end.alpha > 0))
    }
}
