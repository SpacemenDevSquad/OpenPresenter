//! Windows on the computer's own screen that show what a display shows.

use serde::{Deserialize, Serialize};

/// The colors behind a pop-out preview: the operator's own backdrop, so the
/// window looks like the rest of the app. A linear gradient, as in CSS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backdrop {
    /// The way the colors run, in degrees: 0 upward, 90 to the right, 135
    /// toward the bottom-right corner.
    pub angle: u16,
    /// The colors in order. One color is a flat background.
    pub stops: Vec<BackdropStop>,
}

/// One color of a [`Backdrop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackdropStop {
    /// Red, green and blue, in sRGB.
    pub color: [u8; 3],
    /// Where it is along the gradient, in percent.
    pub percent: u8,
}
