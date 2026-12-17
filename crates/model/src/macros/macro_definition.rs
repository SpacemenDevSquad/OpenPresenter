//! A macro and how it is shown.

use crate::macros::blocks::BlockStack;
use serde::{Deserialize, Serialize};

/// A macro (ADR-0014): blocks snapped together into
/// stacks on the Macros tab's canvas, as in Scratch. The blocks don't run
/// yet; they are kept as built.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Macro {
    /// Its name in the macro list.
    pub name: String,
    /// Its stacks of blocks, in the order they were placed.
    pub stacks: Vec<BlockStack>,
    /// The symbol shown with its name, to find it quickly (ADR-0014).
    #[serde(default)]
    pub symbol: MacroSymbol,
    /// Pinned: shown in the Show tab's Macros area (ADR-0014).
    #[serde(default)]
    pub pinned: bool,
    /// The key that runs it, even while another app is in front
    /// (ADR-0015), as the `global-hotkey` crate writes it: modifiers, then
    /// a W3C key code, such as `control+alt+Digit1` or `F5`. `None` for
    /// none.
    #[serde(default)]
    pub hotkey: Option<String>,
}

/// The symbols a macro can have (ADR-0014): simple line icons the
/// operator draws the same on every computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[allow(missing_docs)] // Each is named after what it shows.
pub enum MacroSymbol {
    Play,
    Pause,
    Stop,
    Next,
    Back,
    Music,
    Microphone,
    Speaker,
    Mute,
    Light,
    #[default]
    Star,
    Heart,
    Cross,
    Book,
    Clock,
    Bell,
    Megaphone,
    Camera,
    Video,
    Picture,
    Sun,
    Moon,
    Flag,
    Lightning,
}

impl MacroSymbol {
    /// Every symbol, in the order the symbol picker shows them.
    pub const ALL: [MacroSymbol; 24] = [
        MacroSymbol::Play,
        MacroSymbol::Pause,
        MacroSymbol::Stop,
        MacroSymbol::Next,
        MacroSymbol::Back,
        MacroSymbol::Music,
        MacroSymbol::Microphone,
        MacroSymbol::Speaker,
        MacroSymbol::Mute,
        MacroSymbol::Light,
        MacroSymbol::Star,
        MacroSymbol::Heart,
        MacroSymbol::Cross,
        MacroSymbol::Book,
        MacroSymbol::Clock,
        MacroSymbol::Bell,
        MacroSymbol::Megaphone,
        MacroSymbol::Camera,
        MacroSymbol::Video,
        MacroSymbol::Picture,
        MacroSymbol::Sun,
        MacroSymbol::Moon,
        MacroSymbol::Flag,
        MacroSymbol::Lightning,
    ];

    /// Its place in [`MacroSymbol::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|symbol| *symbol == self)
            .unwrap_or_default()
    }

    /// The symbol at `index` of [`MacroSymbol::ALL`] (the default one if
    /// there is none).
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/macro_definition.rs"]
mod tests;
