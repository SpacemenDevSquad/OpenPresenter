use crate::app::content::image::made_size;

#[test]
fn videos_are_made_at_the_size_shown_but_never_larger() {
    // A quarter of a 4K screen: a 1080p video is made at that size.
    assert_eq!(made_size((1920, 1080), (1028, 664)), (1028, 664));
    // Full screen on a bigger display: the video's own size.
    assert_eq!(made_size((1920, 786), (4112, 2658)), (1920, 786));
    // Odd sizes become even; nothing known yet: the video's size.
    assert_eq!(made_size((1920, 1080), (641, 361)), (642, 362));
    assert_eq!(made_size((1280, 720), (0, 0)), (1280, 720));
}
