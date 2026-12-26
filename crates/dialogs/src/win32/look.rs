//! The colors and font of messages on Windows, given by the app so they
//! match its theme.

use std::path::PathBuf;
use std::sync::Mutex;

/// A color: red, green, blue and alpha, 0 to 255.
pub type Rgba = [u8; 4];

/// How messages look on Windows. The app sets it with [`set_look`] when it
/// starts and whenever its theme changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The dialog's background (opaque).
    pub surface: Rgba,
    /// The line around the dialog.
    pub edge: Rgba,
    /// The title and the words on buttons.
    pub text: Rgba,
    /// The text under the title.
    pub muted_text: Rgba,
    /// A button that isn't the main one.
    pub control: Rgba,
    /// That button under the pointer.
    pub hover: Rgba,
    /// The line around a button that isn't the main one.
    pub line: Rgba,
    /// The main button, a gradient from left to right.
    pub main: [Rgba; 2],
    /// The main button under the pointer.
    pub main_hover: [Rgba; 2],
    /// The ring around the button that has the keyboard.
    pub focus: Rgba,
    /// The font file to use; without one, Segoe UI.
    pub font: Option<PathBuf>,
}

impl Default for Look {
    /// Plain dark grays, until the app gives its own.
    fn default() -> Look {
        Look {
            surface: [0x1D, 0x1D, 0x20, 0xFF],
            edge: [0xFF, 0xFF, 0xFF, 0x4D],
            text: [0xF2, 0xF2, 0xF7, 0xFF],
            muted_text: [0xA3, 0xA3, 0xA9, 0xFF],
            control: [0xFF, 0xFF, 0xFF, 0x14],
            hover: [0xFF, 0xFF, 0xFF, 0x26],
            line: [0xFF, 0xFF, 0xFF, 0x1A],
            main: [[0x5C, 0x5C, 0x66, 0xFF], [0x82, 0x82, 0x8C, 0xFF]],
            main_hover: [[0x6E, 0x6E, 0x78, 0xFF], [0x94, 0x94, 0x9E, 0xFF]],
            focus: [0xD6, 0xD6, 0xDC, 0xFF],
            font: None,
        }
    }
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

/// Sets how the next messages look.
pub fn set_look(look: Look) {
    // A panic elsewhere while it was held leaves nothing half-written: the
    // value is replaced whole.
    let mut stored = LOOK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *stored = Some(look);
}

/// How messages look now.
pub(crate) fn current() -> Look {
    LOOK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}
