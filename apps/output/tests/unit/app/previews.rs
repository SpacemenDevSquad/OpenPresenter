use crate::app::previews::{default_look, info_text};

#[test]
fn the_row_shows_the_display_size_then_its_frame_times() {
    assert_eq!(info_text((1920, 1080), ""), "1920 × 1080");
    assert_eq!(
        info_text((1920, 1080), "draw 0.20 ms (worst 0.40)"),
        "1920 × 1080  |  draw 0.20 ms (worst 0.40)"
    );
}

#[test]
fn until_the_operator_says_previews_are_dark() {
    let look = default_look();
    assert_eq!(look.backdrop.stops.len(), 1);
    assert_eq!(look.backdrop.stops[0].color, [0x13, 0x13, 0x15]);
}
