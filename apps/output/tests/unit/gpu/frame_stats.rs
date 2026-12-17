use crate::gpu::frame_stats::FrameStats;
use std::time::{Duration, Instant};

#[test]
fn no_label_without_frames_or_too_soon() {
    let start = Instant::now();
    let mut stats = FrameStats::new(start);
    assert_eq!(stats.take_label(start + Duration::from_secs(1)), None);
    stats.record(start, Duration::from_millis(1), false);
    assert_eq!(stats.take_label(start + Duration::from_millis(10)), None);
}

#[test]
fn label_reports_draw_time_and_frame_rate() {
    let start = Instant::now();
    let mut stats = FrameStats::new(start);
    let frame = Duration::from_micros(16_667);
    for index in 0..4 {
        stats.record(start + frame * index, Duration::from_millis(2), index > 0);
    }
    let label = stats
        .take_label(start + Duration::from_millis(300))
        .expect("label");
    assert_eq!(
        label,
        "draw 2.00 ms (worst 2.00)  |  frame 16.7 ms = 60 fps (worst 16.7 ms)"
    );
    // A new window starts empty.
    assert_eq!(stats.take_label(start + Duration::from_secs(1)), None);
}

#[test]
fn idle_gaps_are_not_counted_as_frame_intervals() {
    let start = Instant::now();
    let mut stats = FrameStats::new(start);
    stats.record(start, Duration::from_millis(1), false);
    stats.record(
        start + Duration::from_secs(5),
        Duration::from_millis(1),
        false,
    );
    let label = stats
        .take_label(start + Duration::from_secs(6))
        .expect("label");
    assert!(!label.contains("fps"), "{label}");
}
