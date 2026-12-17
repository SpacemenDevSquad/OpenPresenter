//! Slides and elements as things to add, delete, copy, paste and duplicate,
//! and undo/redo of every change to the playlist or opened library deck.
//!
//! Slides are numbered across what the grid shows (the playlist, or the
//! opened library deck). Copy and paste use the app's own clipboard, so a
//! slide or element pastes with all its settings; it isn't shared with
//! other apps.

pub(crate) mod changes;
pub(crate) mod clipboard;
pub(crate) mod selection;
pub(crate) mod undo;
