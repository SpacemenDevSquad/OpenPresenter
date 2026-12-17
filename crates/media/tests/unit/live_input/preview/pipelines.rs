use crate::live_input::preview::pipelines::small_mode;
use gstreamer as gst;

#[test]
fn the_preview_mode_is_small_and_16_by_9() {
    if crate::gstreamer_setup::init().is_err() {
        return;
    }
    let caps: gst::Caps = "video/x-raw, width=1552, height=1552; \
             video/x-raw, width=640, height=480; \
             video/x-raw, width=1920, height=1080; \
             video/x-raw, width=1280, height=720"
        .parse()
        .expect("caps");
    assert_eq!(small_mode(&caps), Some((1280, 720)));
    let square: gst::Caps = "video/x-raw, width=800, height=800".parse().expect("caps");
    assert_eq!(small_mode(&square), Some((800, 800)));
}
