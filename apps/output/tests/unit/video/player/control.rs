use crate::video::player::trim::Trim;
use crate::video::player::{Frame, PlaySettings, Player};
use gstreamer as gst;
use std::time::{Duration, Instant};

/// Where a picture is in the video, in milliseconds (not its raw
/// timestamp, which H.264 starts late).
fn video_ms(frame: &Frame) -> Option<u64> {
    let time = frame.sample.buffer()?.pts()?;
    let segment = frame.sample.segment()?.downcast_ref::<gst::ClockTime>()?;
    segment.to_stream_time(time).map(gst::ClockTime::mseconds)
}

/// Waits up to five seconds for `done`.
fn until(mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Like the playback test: set `OPENPRESENTER_VIDEO_SAMPLES` to a folder
/// of videos (each at least three seconds long) to pause, move and play
/// each to its end. Skipped otherwise (as in CI). Silent.
#[test]
fn real_videos_pause_move_and_end_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
        return;
    };
    for entry in std::fs::read_dir(folder)
        .expect("the folder exists")
        .flatten()
    {
        let path = std::fs::canonicalize(entry.path()).expect("a real file");
        let player = Player::start(
            &path,
            PlaySettings {
                looping: false,
                trim: Trim::default(),
                volume: 0.0,
                from_ms: None,
                audio_sink: None,
                size: Some((64, 36)),
                sound_only: false,
            },
            || {},
            || {},
            || {},
        )
        .expect("starts");
        let name = path.display();
        assert!(
            until(|| player.duration_ms().is_some()),
            "{name}: no length"
        );
        assert!(!player.is_paused());

        player.set_paused(true);
        assert!(player.is_paused());
        std::thread::sleep(Duration::from_millis(200));
        let paused_at = player.position_ms().unwrap_or(0);
        std::thread::sleep(Duration::from_millis(400));
        let later = player.position_ms().unwrap_or(0);
        assert!(
            later.abs_diff(paused_at) < 50,
            "{name}: moved from {paused_at} to {later} while paused"
        );

        player.seek(1000);
        assert!(
            until(|| player
                .position_ms()
                .is_some_and(|at| at.abs_diff(1000) < 100)),
            "{name}: didn't move to 1 s"
        );

        // Dragging the bar while paused: many jumps, one at a time, and
        // the picture it stops on is the last one asked for.
        while player.take_frame().is_some() {}
        for position_ms in (1100..=2000).step_by(100) {
            player.seek(position_ms);
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut shown = None;
        assert!(
            until(|| {
                if let Some(frame) = player.take_frame() {
                    shown = video_ms(&frame);
                }
                shown.is_some_and(|at| at.abs_diff(2000) < 100)
            }),
            "{name}: stopped on {shown:?}, not 2 s"
        );
        assert!(player.is_paused(), "{name}: dragging made it play");

        // From near the end, it plays out and counts as paused.
        let duration = player.duration_ms().unwrap_or(0);
        player.seek(duration.saturating_sub(300));
        player.set_paused(false);
        assert!(until(|| player.is_paused()), "{name}: didn't end");

        // Played again, it starts over.
        player.set_paused(false);
        assert!(
            until(|| !player.is_paused() && player.position_ms().is_some_and(|at| at < 1000)),
            "{name}: didn't start over"
        );
    }
}
