use crate::color::Color;
use crate::defaults::DEFAULT_FONT_FAMILY;
use crate::elements::element::Element;
use crate::elements::shapes::Rectangle;
use crate::frame::{Frame, SlideSize};
use crate::slides::labels::SlideLabel;
use crate::slides::slide::{Slide, slides_from_text};
use crate::test_support::texts;
use crate::text::style::TextAlignment;
use crate::text::text_box::TextBox;

#[test]
fn a_slide_splits_and_merges_keeping_its_look() {
    let size = SlideSize::default();
    let mut slide = Slide::from_text("One\nTwo", size);
    slide.label = Some(SlideLabel {
        name: "Verse 1".into(),
        color: Color::WHITE,
    });
    slide
        .elements
        .insert(0, Element::Rectangle(Rectangle::new_on(size)));
    slide.actions = vec![crate::SlideAction::Macro {
        key: 7,
        name: "Walk-in".into(),
    }];
    let next = slide.split_at(1, 4).expect("a text box");
    assert_eq!(slide.actions.len(), 1, "it keeps its actions");
    assert!(next.actions.is_empty(), "they run once, not twice");
    assert_eq!(slide.text(), "One");
    assert_eq!(next.text(), "Two");
    assert_eq!(next.elements.len(), 2, "the same look");
    assert!(next.label.is_none(), "the section carries on");
    assert!(slide.split_at(0, 0).is_none(), "not a text box");
    // At the end of a line (before its break): the break goes too.
    let mut lines = Slide::from_text("One\nTwo", size);
    let rest = lines.split_at(0, 3).expect("a text box");
    assert_eq!((lines.text(), rest.text()), ("One".into(), "Two".into()));
    // Merged back.
    let mut first = Slide::from_text("One", size);
    assert!(first.merge(&next, 0));
    assert_eq!(first.text(), "One\nTwo");
    // Extra boxes of the next slide go into the last one.
    let mut two_boxes = Slide::from_text("A", size);
    two_boxes
        .elements
        .push(Element::Text(TextBox::filling(size, "B")));
    let mut one_box = Slide::from_text("X", size);
    assert!(one_box.merge(&two_boxes, 0));
    assert_eq!(one_box.text(), "X\nA\nB");
    // A split copies the other boxes: joining back doesn't double them.
    let mut lyrics = Slide::from_text("One\nTwo", size);
    lyrics
        .elements
        .push(Element::Text(TextBox::filling(size, "bob")));
    let after = lyrics.split_at(0, 4).expect("a text box");
    assert!(lyrics.clone().merge(&after, 0));
    let mut joined = lyrics.clone();
    joined.merge(&after, 0);
    assert_eq!(joined.text(), "One\nTwo\nbob");
    // Joined from the second box: the first ones stay as they are when
    // the same, and the second box joins even with the same text.
    let mut from_second = lyrics.clone();
    let mut same_first = after.clone();
    if let Some(Element::Text(text_box)) = same_first.elements.first_mut() {
        text_box.set_text("One".into());
    }
    if let Some(Element::Text(text_box)) = from_second.elements.first_mut() {
        text_box.set_text("One".into());
    }
    assert!(from_second.merge(&same_first, 1));
    assert_eq!(from_second.text(), "One\nbob\nbob");
    // The box joined from always joins, even with the same text.
    let mut repeated = Slide::from_text("Hallelujah", size);
    assert!(repeated.merge(&Slide::from_text("Hallelujah", size), 0));
    assert_eq!(repeated.text(), "Hallelujah\nHallelujah");
    // Nothing to put text into: no merge.
    let mut blank = Slide::default();
    assert!(!blank.merge(&Slide::from_text("Lost", size), 0));
    assert!(blank.merge(&Slide::default(), 0));
}

#[test]
fn blank_line_separates_slides() {
    assert_eq!(
        texts("Amazing grace\nHow sweet the sound\n\nThat saved a wretch\nLike me"),
        [
            "Amazing grace\nHow sweet the sound",
            "That saved a wretch\nLike me"
        ]
    );
}

#[test]
fn several_blank_lines_count_as_one_break() {
    assert_eq!(texts("One\n\n\n\nTwo"), ["One", "Two"]);
}

#[test]
fn whitespace_only_lines_are_blank() {
    assert_eq!(texts("One\n   \t\nTwo"), ["One", "Two"]);
}

#[test]
fn windows_line_endings_are_accepted() {
    assert_eq!(texts("A\r\nB\r\n\r\nC\r\n"), ["A\nB", "C"]);
}

#[test]
fn leading_and_trailing_blank_lines_are_ignored() {
    assert_eq!(texts("\n\n  \nOnly slide\n\n\n"), ["Only slide"]);
}

#[test]
fn trailing_whitespace_is_trimmed_but_indentation_kept() {
    assert_eq!(texts("  indented   \nnext  "), ["  indented\nnext"]);
}

#[test]
fn empty_text_gives_no_slides() {
    assert!(slides_from_text("", SlideSize::default()).is_empty());
    assert!(slides_from_text("\n \n\t\n", SlideSize::default()).is_empty());
}

#[test]
fn a_text_slide_fills_the_slide_inside_the_margin() {
    let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
    let text_box = slide.text_boxes().next().expect("one box");
    assert_eq!(
        text_box.frame,
        Frame {
            x: 96,
            y: 54,
            width: 1728,
            height: 972,
            rotation: 0
        }
    );
    assert_eq!(text_box.style.font_size, 108);
    assert_eq!(text_box.style.font_family, DEFAULT_FONT_FAMILY);
    assert!(!text_box.style.autosize);
    assert_eq!(text_box.style.color, Color::WHITE);
    assert_eq!(text_box.style.alignment, TextAlignment::Center);
}

#[test]
fn scaling_stretches_boxes_and_keeps_text_fitting() {
    let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
    let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
    let text_box = scaled.text_boxes().next().expect("one box");
    assert_eq!(
        text_box.frame,
        Frame {
            x: 72,
            y: 54,
            width: 1296,
            height: 972,
            rotation: 0
        }
    );
    // 1440/1920 = 0.75 is the smaller stretch.
    assert_eq!(text_box.style.font_size, 81);
    assert_eq!(
        slide.scaled(SlideSize::WIDESCREEN, SlideSize::WIDESCREEN),
        slide
    );
}

#[test]
fn slide_text_joins_boxes() {
    let size = SlideSize::default();
    let mut slide = Slide::from_text("One", size);
    slide
        .elements
        .push(Element::Rectangle(Rectangle::new_on(size)));
    slide
        .elements
        .push(Element::Text(TextBox::filling(size, "")));
    slide
        .elements
        .push(Element::Text(TextBox::filling(size, "Two")));
    assert_eq!(slide.text(), "One\nTwo");
}

#[test]
fn a_slide_uses_its_own_transition_over_its_decks() {
    use crate::transitions::{Direction, Transition, TransitionKind};
    let deck = Transition {
        kind: TransitionKind::Fade,
        duration_ms: 500,
        direction: Direction::Left,
    };
    let mut slide = Slide::blank(SlideSize::default());
    assert_eq!(slide.transition_into(deck), deck);
    let own = Transition {
        kind: TransitionKind::Push,
        duration_ms: 800,
        direction: Direction::Up,
    };
    slide.transition = Some(own);
    assert_eq!(slide.transition_into(deck), own);
    // Its own None is a cut, even in a deck that fades.
    slide.transition = Some(Transition::default());
    assert_eq!(slide.transition_into(deck).kind, TransitionKind::None);
}
