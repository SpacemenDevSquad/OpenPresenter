use crate::app::playing::video_error::video_message;
use slide_render::SlideRenderer;

#[test]
fn a_video_message_fills_the_video_with_text_on_gray() {
    let mut renderer = SlideRenderer::new();
    let message =
        video_message(&mut renderer, "This video is still converting.", 640, 360).expect("draws");
    assert_eq!((message.width, message.height), (640, 360));
    assert_eq!(message.rgba.len(), 640 * 360 * 4);
    assert_eq!(&message.rgba[..4], &[0x3A, 0x3A, 0x45, 255], "gray, opaque");
    let light = message
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 200)
        .count();
    assert!(light > 100, "the text is drawn ({light} light pixels)");
}
