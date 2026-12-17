//! What the tests beside it share.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{FORWARD, WHEN_MACRO_RUNS};

/// A canvas with one stack: "When this macro runs", then "forward 1
/// slides", at (100, 100).
pub(crate) fn canvas() -> Canvas {
    let mut canvas = Canvas::default();
    canvas.start_new(WHEN_MACRO_RUNS, 100.0, 100.0);
    canvas.drop(false);
    canvas.start_new(FORWARD, 103.0, 166.0);
    canvas.drop(false);
    canvas
}
