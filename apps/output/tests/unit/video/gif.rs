use crate::video::gif::GifPlayer;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A 2-frame, 4 x 4 GIF: red, then blue, each for 30 ms.
fn two_frames() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .expect("repeat");
        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            let buffer = image::RgbaImage::from_pixel(4, 4, image::Rgba(color));
            let frame =
                image::Frame::from_parts(buffer, 0, 0, image::Delay::from_numer_denom_ms(30, 1));
            encoder.encode_frame(frame).expect("encodes");
        }
    }
    bytes
}

#[test]
fn frames_follow_one_another_and_loop() {
    let (wake, woken) = mpsc::channel();
    let bytes = two_frames();
    let player = GifPlayer::start(
        move || Some(bytes),
        move || {
            let _ = wake.send(());
        },
    )
    .expect("starts");
    let mut reds = 0;
    let mut blues = 0;
    while reds < 2 || blues < 2 {
        woken
            .recv_timeout(Duration::from_secs(5))
            .expect("a frame arrives");
        if let Some(frame) = player.take_frame() {
            assert_eq!((frame.width, frame.height), (4, 4));
            match frame.rgba[..4] {
                [255, 0, 0, 255] => reds += 1,
                [0, 0, 255, 255] => blues += 1,
                ref other => panic!("unexpected color {other:?}"),
            }
        }
    }
    let started = Instant::now();
    drop(player);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "stops quickly"
    );
}

/// Set `OPENPRESENTER_GIF_SAMPLE` to an animated GIF to play its first
/// frames. Skipped when it isn't set (as in CI).
#[test]
fn a_real_gif_plays_when_available() {
    let Some(path) = std::env::var_os("OPENPRESENTER_GIF_SAMPLE") else {
        return;
    };
    let bytes = std::fs::read(path).expect("reads");
    let (wake, woken) = mpsc::channel();
    let player = GifPlayer::start(
        move || Some(bytes),
        move || {
            let _ = wake.send(());
        },
    )
    .expect("starts");
    let started = Instant::now();
    let mut frames = 0;
    while frames < 10 {
        woken
            .recv_timeout(Duration::from_secs(5))
            .expect("a frame arrives");
        if let Some(frame) = player.take_frame() {
            assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
            frames += 1;
        }
    }
    eprintln!("10 frames in {:.2} s", started.elapsed().as_secs_f32());
}
