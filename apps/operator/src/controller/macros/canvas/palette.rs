//! What is chosen in the menus of the palette's blocks (ADR-0014): a block
//! dragged out takes those choices, and the palette keeps them for the
//! next one until OpenPresenter quits.

use crate::controller::macros::canvas::values::{Choice, Value, default_value, menu_for};
use std::collections::HashMap;

/// The palette blocks' menu choices, by kind and place.
#[derive(Debug, Default)]
pub(crate) struct PaletteChoices {
    chosen: HashMap<(i32, usize), Value>,
}

impl PaletteChoices {
    /// The values a block of `kind` comes out of the palette with: what
    /// was chosen in its menus, and otherwise what it starts with.
    pub(crate) fn values(&self, kind: i32) -> [Value; 2] {
        let mut values = default_value(kind);
        for (slot, value) in values.iter_mut().enumerate() {
            if let Some(chosen) = self.chosen.get(&(kind, slot)) {
                *value = chosen.clone();
            }
        }
        values
    }

    /// The menu the palette's block of `kind` offers in place `slot` (see
    /// [`menu_for`]).
    pub(crate) fn menu_of(&self, kind: i32, slot: usize) -> Option<Option<Choice>> {
        menu_for(default_value(kind).get(slot)?)
    }

    /// `chosen` was picked in the palette's block of `kind`, in place
    /// `slot`; only a value of the kind that place holds is kept. Returns
    /// whether it changed.
    pub(crate) fn choose(&mut self, kind: i32, slot: usize, chosen: Value) -> bool {
        let Some(start) = default_value(kind).get(slot).cloned() else {
            return false;
        };
        if menu_for(&start).is_none()
            || std::mem::discriminant(&start) != std::mem::discriminant(&chosen)
            || self.values(kind)[slot] == chosen
        {
            return false;
        }
        self.chosen.insert((kind, slot), chosen);
        true
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/palette.rs"]
mod tests;
