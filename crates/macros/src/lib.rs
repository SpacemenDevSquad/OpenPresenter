//! # Macros
//!
//! Macros (ADR-0014) without a window:
//!
//! - [`canvas`]: the blocks on the Macros canvas, and turning them into a
//!   macro and back.
//! - [`runner`]: stepping through a macro, one action at a time.
//! - [`timers`]: how timers count, and reading and writing times.
//!
//! ## Limits
//!
//! No UI, no threads and no waiting: the operator draws the canvas,
//! carries the actions out and keeps the clock.

pub mod canvas;
pub mod runner;
pub mod timers;
