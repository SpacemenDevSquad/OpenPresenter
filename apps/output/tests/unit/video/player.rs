use crate::video::player::trim::Trim;
use crate::video::player::{Frame, Pixels, PlaySettings, Player};
use gstreamer as gst;
use std::sync::mpsc;

/// Where a picture is in the video, in milliseconds. Not its raw
/// timestamp: files with reordered frames (most H.264) start those later
/// than 0, by the encoder's delay (167 ms in one test file).
fn video_ms(frame: &Frame) -> Option<u64> {
    let time = frame.sample.buffer()?.pts()?;
    let segment = frame.sample.segment()?.downcast_ref::<gst::ClockTime>()?;
    segment.to_stream_time(time).map(gst::ClockTime::mseconds)
}

/// Real videos are big and often private: set
/// `OPENPRESENTER_VIDEO_SAMPLES` to a folder of them to play each until
/// its first pictures arrive. Skipped when the variable isn't set (as
/// in CI). The sound starts for a moment.
#[test]
fn real_videos_play_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
        return;
    };
    let mut played = 0;
    for entry in std::fs::read_dir(folder)
        .expect("the folder exists")
        .flatten()
    {
        let path = std::fs::canonicalize(entry.path()).expect("a real file");
        // The whole video, a trimmed part (ADR-0011), and a skip from
        // 0.5 s to 1.5 s (ADR-0011).
        for trim in [
            Trim::default(),
            Trim {
                parts: vec![(1000, Some(2000))],
            },
            Trim {
                parts: vec![(0, Some(500)), (1500, Some(2500))],
            },
        ] {
            let (wake, woken) = mpsc::channel();
            let started = std::time::Instant::now();
            let player = Player::start(
                &path,
                PlaySettings {
                    looping: false,
                    trim: trim.clone(),
                    volume: 1.0,
                    from_ms: None,
                    audio_sink: None,
                    size: None,
                    sound_only: false,
                },
                move || {
                    let _ = wake.send(());
                },
                || {},
                || {},
            )
            .expect("starts");
            let mut sizes = Vec::new();
            let mut times = Vec::new();
            // The first pictures; with a skip, until after it.
            let wanted_ms = if trim.parts.len() > 1 { 1700 } else { 0 };
            while sizes.len() < 2 || times.last().is_some_and(|&ms| ms < wanted_ms) {
                woken
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("a picture arrives");
                if let Some(frame) = player.take_frame() {
                    if let Some(ms) = video_ms(&frame) {
                        times.push(ms);
                    }
                    frame.with_pixels(|width, height, pixels| {
                        // The decoder's planes, for the GPU (ADR-0011).
                        let Pixels::Yuv(planes) = pixels else {
                            panic!("{}: not YUV", path.display());
                        };
                        assert!(planes.strides[0] >= width);
                        assert!(
                            planes.planes[0].len()
                                >= (planes.strides[0] * (height - 1) + width) as usize
                        );
                        assert!(!planes.planes[1].is_empty());
                        sizes.push((width, height));
                    });
                }
            }
            for &ms in &times {
                let inside = trim.parts.iter().any(|&(start, end)| {
                    ms + 100 >= start && end.is_none_or(|end| ms <= end + 100)
                });
                assert!(
                    inside,
                    "{}: a picture at {ms} ms, outside {trim:?}",
                    path.display()
                );
            }
            eprintln!(
                "{} ({trim:?}): {}x{}, first pictures after {:.2} s",
                path.display(),
                sizes[0].0,
                sizes[0].1,
                started.elapsed().as_secs_f32()
            );
            drop(player);
        }
        // Carrying on from 1.5 s into a silent sink, as when the sound
        // device is unplugged (ADR-0012).
        let (wake, woken) = mpsc::channel();
        let silent = gst::ElementFactory::make("fakesink")
            .property("sync", true)
            .build()
            .expect("fakesink");
        let player = Player::start(
            &path,
            PlaySettings {
                looping: false,
                trim: Trim::default(),
                volume: 1.0,
                from_ms: Some(1500),
                audio_sink: Some(silent),
                // Shown small: made small (ADR-0011).
                size: Some((320, 180)),
                sound_only: false,
            },
            move || {
                let _ = wake.send(());
            },
            || {},
            || {},
        )
        .expect("starts");
        let first = loop {
            woken
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("a picture arrives");
            if let Some(ms) = player.take_frame().as_ref().and_then(video_ms) {
                break ms;
            }
        };
        assert!(
            first + 100 >= 1500,
            "{}: started at {first} ms",
            path.display()
        );
        let mut small = None;
        while small.is_none() {
            woken
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("a picture arrives");
            if let Some(frame) = player.take_frame() {
                frame.with_pixels(|width, height, _| small = Some((width, height)));
            }
        }
        assert_eq!(
            small,
            Some((320, 180)),
            "pictures are made at the size asked"
        );
        drop(player);
        played += 1;
    }
    assert!(played > 0, "no videos in the folder");
}
