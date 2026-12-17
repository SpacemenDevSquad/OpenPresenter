//! Gradients.

use crate::color::Color;
use serde::{Deserialize, Serialize};

/// What turns a color into a gradient (ADR-0005): it starts at that color
/// and runs to a second one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Gradient {
    /// The second color.
    pub end: Color,
    /// Which way it runs, in whole degrees clockwise (0 to 359): 0 is left
    /// to right, 90 top to bottom.
    pub angle: i32,
}

impl Gradient {
    /// Top to bottom, the way new gradients run.
    pub const DOWN: i32 = 90;

    /// A gradient for `start` whose second color stands out from it: black,
    /// or white for a dark (or no) color.
    pub fn from_color(start: Color) -> Self {
        let brightness = u32::from(start.red) + u32::from(start.green) + u32::from(start.blue);
        Self {
            end: if start.alpha == 0 || brightness < 192 {
                Color::WHITE
            } else {
                Color::BLACK
            },
            angle: Self::DOWN,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/gradient.rs"]
mod tests;
