use crate::pictures::gif::gif_frames;
use crate::pictures::import::import;
use crate::test_support::gif;
use model::ImageKind;
use std::io::Cursor;

#[test]
fn animated_gifs_stay_gifs_without_metadata() {
    let stored = import(&gif(3)).expect("imports");
    assert_eq!(stored.kind, ImageKind::Gif);
    assert_eq!((stored.width, stored.height), (4, 4));
    assert_eq!(gif_frames(&stored.bytes), 2, "still animated");
    assert!(
        !stored.bytes.windows(6).any(|chunk| chunk == b"camera"),
        "the comment is gone"
    );
    let mut decoder = gif::DecodeOptions::new()
        .read_info(Cursor::new(&stored.bytes))
        .expect("reads");
    assert_eq!(decoder.repeat(), gif::Repeat::Infinite);
    let mut count = 0;
    while let Some(frame) = decoder.read_next_frame().expect("reads a frame") {
        assert_eq!(frame.delay, 10, "timing kept");
        count += 1;
    }
    assert_eq!(count, 3);
}
