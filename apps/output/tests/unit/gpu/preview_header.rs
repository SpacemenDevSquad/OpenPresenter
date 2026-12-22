use crate::gpu::preview_header::{HEADER_HEIGHT, header_layout};

#[test]
fn the_name_is_left_and_the_frame_times_right_in_the_middle_of_the_row() {
    let (title, info) = header_layout((1280, 800), 2.0, Some((120, 30)), Some((300, 26)));
    let title = title.expect("the name fits");
    let info = info.expect("the frame times fit");
    assert_eq!(info[2], 1280.0 - 24.0, "12 points from the right");
    assert!(title[2] < info[0]);
    // Centered in the row, on whole pixels.
    let row = HEADER_HEIGHT * 2.0;
    assert_eq!(title[1], ((row - 30.0) / 2.0).round());
    assert_eq!(title[1].fract(), 0.0);
    assert_eq!(info[1], ((row - 26.0) / 2.0).round());
}

#[test]
fn the_frame_times_give_way_in_a_narrow_window() {
    let (title, info) = header_layout((520, 400), 1.0, Some((200, 15)), Some((300, 13)));
    assert!(title.is_some());
    assert!(info.is_none());
}

#[test]
fn nothing_is_placed_before_the_text_is_ready() {
    assert_eq!(header_layout((640, 400), 1.0, None, None), (None, None));
}
