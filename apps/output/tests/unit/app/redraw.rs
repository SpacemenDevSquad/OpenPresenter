use crate::app::redraw::{NextRedraw, next_redraw};
use crate::gpu::surface::FrameOutcome;
use std::time::Duration;

#[test]
fn a_skipped_frame_is_redrawn_once_the_window_is_visible() {
    // Regression: a projector plugged back in stayed black until the
    // next key press. Its window was still hidden when the slide was
    // ready, the frame was skipped, and nothing asked for it again.
    let presented = FrameOutcome::Presented {
        waited: Duration::ZERO,
    };
    assert_eq!(
        next_redraw(FrameOutcome::Skipped, false),
        NextRedraw::WhenVisible
    );
    // Mid-fade too: retrying a hidden window at once would spin the CPU.
    assert_eq!(
        next_redraw(FrameOutcome::Skipped, true),
        NextRedraw::WhenVisible
    );
    assert_eq!(next_redraw(FrameOutcome::Retry, false), NextRedraw::Now);
    assert_eq!(next_redraw(presented, true), NextRedraw::Now);
    assert_eq!(next_redraw(presented, false), NextRedraw::Done);
}
