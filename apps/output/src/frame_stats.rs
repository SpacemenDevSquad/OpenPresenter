//! Frame-time measurement for the `--debug` overlay.
//!
//! Collects how much work each frame took (not counting the wait for vsync)
//! and how far apart frames were
//! while something animated, and turns that into a short label a few times
//! a second. Only used when `--debug` is on.

use std::time::{Duration, Instant};

/// How often the label is refreshed while frames are being drawn.
const LABEL_INTERVAL: Duration = Duration::from_millis(250);

/// Running frame-time statistics.
#[derive(Debug)]
pub struct FrameStats {
    window_started: Instant,
    frames: u32,
    draw_total: Duration,
    draw_worst: Duration,
    interval_total: Duration,
    interval_worst: Duration,
    intervals: u32,
    /// When the previous frame finished, if it was part of the same
    /// animation (the gap after an idle period isn't a frame interval).
    previous_frame: Option<Instant>,
}

impl FrameStats {
    /// Starts with no frames recorded.
    pub fn new(now: Instant) -> Self {
        Self {
            window_started: now,
            frames: 0,
            draw_total: Duration::ZERO,
            draw_worst: Duration::ZERO,
            interval_total: Duration::ZERO,
            interval_worst: Duration::ZERO,
            intervals: 0,
            previous_frame: None,
        }
    }

    /// Records a frame that finished at `now` after `draw_time` of CPU work.
    /// `continues_animation` is true if the previous frame was also part of
    /// an animation, so the gap between them is a real frame interval.
    pub fn record(&mut self, now: Instant, draw_time: Duration, continues_animation: bool) {
        self.frames += 1;
        self.draw_total += draw_time;
        self.draw_worst = self.draw_worst.max(draw_time);
        if continues_animation && let Some(previous) = self.previous_frame {
            let interval = now - previous;
            self.interval_total += interval;
            self.interval_worst = self.interval_worst.max(interval);
            self.intervals += 1;
        }
        self.previous_frame = Some(now);
    }

    /// Returns a new label if it is time to refresh it, and starts a new
    /// measuring window.
    pub fn take_label(&mut self, now: Instant) -> Option<String> {
        if self.frames == 0 || now - self.window_started < LABEL_INTERVAL {
            return None;
        }
        let milliseconds = |duration: Duration| duration.as_secs_f64() * 1000.0;
        let draw_average = milliseconds(self.draw_total) / f64::from(self.frames);
        let mut label = format!(
            "draw {draw_average:.2} ms (worst {:.2})",
            milliseconds(self.draw_worst)
        );
        if self.intervals > 0 {
            let interval_average = milliseconds(self.interval_total) / f64::from(self.intervals);
            label.push_str(&format!(
                "  |  frame {interval_average:.1} ms = {:.0} fps (worst {:.1} ms)",
                1000.0 / interval_average,
                milliseconds(self.interval_worst)
            ));
        }
        *self = Self {
            previous_frame: self.previous_frame,
            ..Self::new(now)
        };
        Some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
