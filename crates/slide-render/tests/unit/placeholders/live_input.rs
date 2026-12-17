use crate::placeholders::live_input::live_label;
use crate::renderer::SlideRenderer;
use crate::test_support::{SIZE, pixel};
use model::{Element, Slide};

#[test]
fn live_inputs_are_placeholders_and_a_sound_input_an_icon() {
    let mut live = model::LiveInputBox::new_on(SIZE);
    live.kind = model::LiveKind::Video;
    live.frame = model::Frame {
        x: 0,
        y: 0,
        width: SIZE.width,
        height: SIZE.height,
        rotation: 0,
    };
    let slide = |live: &model::LiveInputBox| Slide {
        elements: vec![Element::LiveInput(live.clone())],
        ..Slide::default()
    };
    let mut renderer = SlideRenderer::new();
    let image = renderer
        .render(&slide(&live), SIZE, 160, 90)
        .expect("draws");
    assert_eq!(
        pixel(&image, 4, 4),
        [0x3A, 0x3A, 0x45, 255],
        "a gray box, not black"
    );
    let symbol = pixel(&image, 75, 38);
    assert!(symbol[0] > 0x80, "the camera symbol: {symbol:?}");
    // The output plays it between the still images (ADR-0013).
    let layers = renderer
        .render_moving(&slide(&live), SIZE, 160, 90, |element| {
            matches!(element, Element::LiveInput(_))
        })
        .expect("draws")
        .expect("it moves");
    assert_eq!(layers.moving().count(), 1);
    // The label names the source, or says what is missing.
    assert_eq!(live_label(&live).text, "No Source");
    live.kind = model::LiveKind::Display;
    assert_eq!(live_label(&live).text, "No Display");
    live.kind = model::LiveKind::None;
    assert_eq!(live_label(&live).text, "No Input");
    live.kind = model::LiveKind::Video;
    live.source = Some(model::InputDevice {
        id: "x".into(),
        name: "Capture Card".into(),
    });
    assert_eq!(live_label(&live).text, "Capture Card");
    // A sound input: an icon for the operator, nothing on the outputs.
    live.kind = model::LiveKind::Audio;
    let image = renderer
        .render(&slide(&live), SIZE, 160, 90)
        .expect("draws");
    assert_eq!(
        pixel(&image, 4, 4),
        [0, 0, 0, 255],
        "nothing for the audience"
    );
    renderer.set_show_audio(true);
    let image = renderer
        .render(&slide(&live), SIZE, 160, 90)
        .expect("draws");
    assert_ne!(pixel(&image, 10, 10), [0, 0, 0, 255], "the operator's icon");
}
