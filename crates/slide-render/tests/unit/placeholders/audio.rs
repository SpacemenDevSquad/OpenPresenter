use crate::renderer::SlideRenderer;
use crate::test_support::{HEIGHT, SIZE, WIDTH, pixel};
use model::{Element, Slide};

#[test]
fn a_sound_shows_as_an_icon_only_for_the_operator() {
    let media = model::MediaId::from_hex(&"ab".repeat(16)).expect("hex");
    let slide = Slide {
        elements: vec![Element::Audio(model::AudioBox::new_on(SIZE, media))],
        ..Slide::default()
    };
    let middle = (WIDTH / 2, HEIGHT / 2);
    // The audience sees nothing.
    let mut renderer = SlideRenderer::new();
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(pixel(&image, middle.0, middle.1), [0, 0, 0, 255]);
    // The operator sees the icon.
    renderer.set_show_audio(true);
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    let corner = pixel(&image, middle.0 - 6, middle.1);
    assert_ne!(corner, [0, 0, 0, 255], "the icon is drawn");
}
