//! The Macros tab (ADR-0014): the macro list, the
//! block canvas, and running macros.
//!
//! Macros are made of blocks snapped together, as in Scratch (the canvas's
//! rules are in [`canvas`]). Each macro is kept in the library database
//! with its blocks, saved whenever they change. Clicking a pinned macro in
//! the Show tab runs it ([`runner`]): every stack that starts with "When this
//! macro runs" runs at once, step by step, waiting where a "Wait" block
//! says to. A running macro is lit, and can't be started again until it is
//! done. A macro is shared with other libraries as a `.opm` file
//! ([`sharing`]).

pub(crate) mod blocks;
mod canvas;
mod hotkeys;
pub(crate) mod list;
mod performing;
pub(crate) mod runner;
pub(crate) mod running;
mod sharing;
pub(crate) mod show_blocks;
pub(crate) mod state;
pub(crate) mod timers;
