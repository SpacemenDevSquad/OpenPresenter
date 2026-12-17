use crate::controller::media::playback::controls::{PREVIEW_SIZE, preview_size};
use crate::controller::media::playback::times::{format_time, parse_time};

#[test]
fn times_show_hundredths() {
    assert_eq!(format_time(0), "0:00.00");
    assert_eq!(format_time(83_456), "1:23.46");
    assert_eq!(format_time(3_723_450), "1:02:03.45");
    assert_eq!(format_time(59_999), "1:00.00", "rounds up into a minute");
}

#[test]
fn typed_times_are_read() {
    assert_eq!(parse_time("83.4"), Some(83_400));
    assert_eq!(parse_time(" 1:23.45 "), Some(83_450));
    assert_eq!(parse_time("1:02:03.45"), Some(3_723_450));
    assert_eq!(parse_time("0:05"), Some(5_000));
    for wrong in ["", "abc", "-1", "1:2:3:4", "1:x", "inf"] {
        assert_eq!(parse_time(wrong), None, "{wrong:?}");
    }
    for ms in [0, 1_230, 83_450, 3_723_450] {
        assert_eq!(parse_time(&format_time(ms)), Some(ms), "round trip");
    }
}

#[test]
fn previews_keep_the_shape_and_never_grow() {
    assert_eq!(preview_size(3840, 2160), (960, 540));
    assert_eq!(preview_size(1080, 1920), (304, 540));
    assert_eq!(preview_size(640, 360), (640, 360));
    assert_eq!(preview_size(0, 0), PREVIEW_SIZE);
}
