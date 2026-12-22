use crate::designs::HiddenKinds;
use crate::elements::audio::AudioBox;
use crate::elements::element::Element;
use crate::elements::live_input::{LiveInputBox, LiveKind};
use crate::frame::SlideSize;

#[test]
fn live_input_is_a_kind_of_its_own_and_scales_like_a_video() {
    let size = SlideSize::STANDARD;
    let mut live = LiveInputBox::new_on(size);
    live.stroke_width = 10;
    live.kind = LiveKind::Video;
    let element = Element::LiveInput(live.clone());
    assert!(HiddenKinds::ALL.hides(&element));
    assert!(!element.is_icon());
    live.kind = LiveKind::Audio;
    let sound = Element::LiveInput(live.clone());
    assert!(!HiddenKinds::ALL.hides(&sound), "sound isn't drawn");
    assert!(sound.is_icon());
    assert_eq!(sound.shown_frame().width, AudioBox::ICON_SIZE);
    live.kind = LiveKind::Video;
    assert!(
        !HiddenKinds {
            live_inputs: false,
            ..HiddenKinds::ALL
        }
        .hides(&element)
    );
    assert!(
        HiddenKinds {
            videos: false,
            ..HiddenKinds::ALL
        }
        .hides(&element),
        "videos alone don't cover it"
    );
    let scaled = element.scaled(0.5, 0.5, 0.5);
    assert_eq!(scaled.frame().width, live.frame.width / 2);
    assert_eq!(scaled.outline().stroke_width, 5);
    assert_eq!(live.volume_factor(), 1.0, "50% is as it comes in");
    assert!(element.media().is_none(), "nothing stored to carry");
}
