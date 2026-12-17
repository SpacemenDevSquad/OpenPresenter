use crate::audio::output::device_id;
use crate::live_input::{LivePlayer, LiveSettings, Picture};
use gstreamer as gst;
use gstreamer::prelude::*;
use std::sync::mpsc;
use std::time::Duration;

fn settings(camera: &str) -> LiveSettings {
    LiveSettings {
        picture: Some(Picture::Camera(camera.into())),
        sound: None,
        volume: 1.0,
        audio_sink: None,
        size: (320, 180),
        showing: true,
    }
}

#[test]
fn a_camera_that_isnt_plugged_in_shows_nothing() {
    let (wake, woken) = mpsc::channel();
    let player = LivePlayer::start(
        settings("no such camera"),
        move || {
            let _ = wake.send(());
        },
        || {},
    )
    .expect("starts");
    assert!(woken.recv_timeout(Duration::from_millis(500)).is_err());
    assert!(player.take_frame().is_none());
    player.set_volume(0.5);
}

/// Opens the first camera (its light comes on, and the system may ask
/// for permission): set `OPENPRESENTER_CAMERA_TEST` to run it. Skipped
/// otherwise (as in CI).
#[test]
fn a_real_camera_gives_pictures_at_the_size_asked() {
    if std::env::var_os("OPENPRESENTER_CAMERA_TEST").is_none()
        || crate::gstreamer_setup::init().is_err()
    {
        return;
    }
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Video/Source"), None);
    monitor.start().expect("lists devices");
    let camera = monitor.devices().into_iter().next().expect("a camera");
    monitor.stop();
    let (wake, woken) = mpsc::channel();
    let player = LivePlayer::start(
        settings(&device_id(&camera)),
        move || {
            let _ = wake.send(());
        },
        || {},
    )
    .expect("starts");
    let mut size = None;
    while size.is_none() {
        woken
            .recv_timeout(Duration::from_secs(10))
            .expect("a picture arrives");
        if let Some(frame) = player.take_frame() {
            frame.with_pixels(|width, height, _, _| size = Some((width, height)));
        }
    }
    assert_eq!(size, Some((320, 180)));
}
