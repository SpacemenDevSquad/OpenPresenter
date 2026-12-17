use crate::color::Color;
use crate::frame::SlideSize;
use crate::slides::labels::{SlideLabel, section_starts};
use crate::slides::slide::Slide;

#[test]
fn sections_start_where_the_label_changes() {
    let size = SlideSize::default();
    let labeled = |name: &str| Slide {
        label: Some(SlideLabel {
            name: name.into(),
            color: SlideLabel::DEFAULT_COLOR,
        }),
        ..Slide::blank(size)
    };
    let slides = [
        Slide::blank(size),
        labeled("Verse 1"),
        labeled("Verse 1"),
        labeled("Chorus"),
        Slide::blank(size),
        labeled("Chorus"),
    ];
    assert_eq!(
        section_starts(&slides),
        [false, true, false, true, false, true]
    );
    // Same name, different color: a new section.
    let mut recolored = labeled("Verse 1");
    recolored.label.as_mut().expect("labeled").color = Color::WHITE;
    assert_eq!(
        section_starts(&[labeled("Verse 1"), recolored]),
        [true, true]
    );
    assert!(section_starts(&[]).is_empty());
}

#[test]
fn scaling_keeps_the_label() {
    let mut slide = Slide::blank(SlideSize::WIDESCREEN);
    slide.label = Some(SlideLabel {
        name: "Bridge".into(),
        color: Color::BLACK,
    });
    let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
    assert_eq!(scaled.label, slide.label);
}
