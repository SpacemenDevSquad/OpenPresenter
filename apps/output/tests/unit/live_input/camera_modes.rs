use crate::live_input::camera_modes::{Mode, best_mode, modes_of};
use gstreamer as gst;

fn mode(width: u32, height: u32, rate: i32) -> Mode {
    Mode {
        width,
        height,
        rate: gst::Fraction::new(rate, 1),
    }
}

#[test]
fn the_camera_mode_fits_the_elements_shape_and_size() {
    // The FaceTime camera's modes.
    let modes = [
        mode(1552, 1552, 30),
        mode(1328, 1760, 30),
        mode(640, 480, 30),
        mode(1280, 720, 30),
        mode(1920, 1080, 30),
    ];
    assert_eq!(best_mode(&modes, (1600, 900)), Some(mode(1920, 1080, 30)));
    assert_eq!(
        best_mode(&modes, (640, 360)),
        Some(mode(1280, 720, 30)),
        "the smallest that is large enough"
    );
    assert_eq!(best_mode(&modes, (800, 800)), Some(mode(1552, 1552, 30)));
    assert_eq!(best_mode(&modes, (400, 300)), Some(mode(640, 480, 30)));
    assert_eq!(
        best_mode(&[mode(1920, 1080, 30), mode(1920, 1080, 60)], (1920, 1080)),
        Some(mode(1920, 1080, 60))
    );
    assert_eq!(best_mode(&[], (1920, 1080)), None);
}

#[test]
fn modes_are_read_from_a_cameras_caps() {
    if media::gstreamer_setup::init().is_err() {
        return;
    }
    let caps: gst::Caps = "video/x-raw(memory:GLMemory), width=1920, height=1080, framerate=30/1; \
             video/x-raw, width=1920, height=1080, framerate=[ 15/1, 30/1 ]; \
             video/x-raw, width=640, height=480, framerate={ 15/1, 120/1 }"
        .parse()
        .expect("caps");
    assert_eq!(modes_of(&caps), [mode(1920, 1080, 30), mode(640, 480, 15)]);
}
