use crate::live_input::preview::{LivePreview, LivePreviewEvent, PreviewSource, level};

#[test]
fn levels_run_from_silent_to_loud() {
    assert_eq!(level(&[]), 0.0);
    assert_eq!(level(&[0.0; 100]), 0.0);
    assert!((level(&[1.0; 100]) - 1.0).abs() < 1e-6);
    let quiet = level(&[0.01; 100]);
    assert!((quiet - 0.25).abs() < 1e-3, "-40 dB: {quiet}");
    assert_eq!(level(&[0.002; 100]), 0.0, "-54 dB: a quiet room");
}

#[test]
fn a_missing_source_says_so() {
    let (sender, received) = std::sync::mpsc::channel();
    let preview = LivePreview::start(
        PreviewSource::Camera("no such camera".into()),
        move |event| {
            let _ = sender.send(matches!(event, LivePreviewEvent::Unavailable));
        },
    )
    .expect("starts");
    // Long: GStreamer's first use on a computer (or after it was
    // updated) looks through every plugin, which can take half a minute.
    assert_eq!(
        received.recv_timeout(std::time::Duration::from_secs(120)),
        Ok(true)
    );
    drop(preview);
}

/// Opens the first camera and sound input (the camera's light comes
/// on; the system may ask for permission): set
/// `OPENPRESENTER_CAMERA_TEST` to run it. Skipped otherwise (as in CI).
#[test]
fn real_sources_give_a_small_picture_and_levels() {
    if std::env::var_os("OPENPRESENTER_CAMERA_TEST").is_none() {
        return;
    }
    let camera = crate::video_inputs().into_iter().next().expect("a camera");
    let (sender, received) = std::sync::mpsc::channel();
    let preview = LivePreview::start(PreviewSource::Camera(camera.id), move |event| {
        if let LivePreviewEvent::Picture {
            width,
            height,
            rgba,
        } = event
        {
            let _ = sender.send((width, height, rgba.len()));
        }
    })
    .expect("starts");
    let (width, height, bytes) = received
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("a picture");
    assert_eq!(width, 320);
    assert!((170..=250).contains(&height), "16:9 or 4:3: {height}");
    assert_eq!(bytes, (width * height * 4) as usize);
    drop(preview);
    let sound = crate::sound_inputs()
        .into_iter()
        .next()
        .expect("a sound input");
    let (sender, received) = std::sync::mpsc::channel();
    let preview = LivePreview::start(PreviewSource::Sound(sound.id), move |event| {
        if let LivePreviewEvent::Level(level) = event {
            let _ = sender.send(level);
        }
    })
    .expect("starts");
    let level = received
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("a level");
    assert!((0.0..=1.0).contains(&level));
    drop(preview);
}
