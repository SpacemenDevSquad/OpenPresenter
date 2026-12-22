use crate::designs::{Design, HiddenKinds};
use crate::elements::element::Element;
use crate::elements::shapes::{Ellipse, Rectangle};
use crate::frame::SlideSize;
use crate::slides::labels::SlideLabel;
use crate::slides::slide::Slide;
use crate::test_support::theme_with_import_box;
use crate::text::text_box::{TextBox, TextSource};

#[test]
fn a_theme_applied_to_a_slide_keeps_only_its_words() {
    let theme = theme_with_import_box(2);
    let mut slide = Slide::from_text("Line one\nLine two", SlideSize::default());
    slide
        .elements
        .push(Element::Ellipse(Ellipse::new_on(SlideSize::default())));
    slide.label = Some(SlideLabel {
        name: "Chorus".into(),
        color: SlideLabel::DEFAULT_COLOR,
    });
    slide.disabled = true;
    let themed = theme
        .applied_to(&slide, SlideSize::default())
        .expect("themed");
    assert_eq!(themed.text(), "Line one\nLine two");
    assert!(
        !themed
            .elements
            .iter()
            .any(|element| matches!(element, Element::Ellipse(_))),
        "the slide's other elements are gone"
    );
    assert!(
        matches!(themed.elements[0], Element::Rectangle(_)),
        "the theme's are there"
    );
    assert_eq!(themed.label, slide.label);
    assert!(themed.disabled);
    // A 4:3 deck: the 16:9 theme is scaled to fit.
    let standard = theme
        .applied_to(&slide, SlideSize::STANDARD)
        .expect("themed");
    assert_eq!(standard.elements[0].frame().width, 1440 * 2 / 5);
}

#[test]
fn a_screen_shows_the_live_slide_with_its_own_elements_on_top() {
    let size = SlideSize::default();
    let slides: Vec<Slide> = ["One\nlines", "Two", "Off", "Four"]
        .iter()
        .map(|text| {
            let mut slide = Slide::from_text(*text, size);
            slide
                .elements
                .push(Element::Rectangle(Rectangle::new_on(size)));
            slide
        })
        .collect();
    let mut slides = slides;
    slides[2].disabled = true;
    let mut screen = Design::new("Back");
    for source in [
        TextSource::PreviousSlide,
        TextSource::CurrentSlide,
        TextSource::NextSlide,
    ] {
        let mut text_box = TextBox::filling(size, "typed");
        text_box.text_source = Some(source);
        screen.slide.elements.push(Element::Text(text_box));
    }
    // Shown: the live slide's two elements, then the screen's three.
    let view = screen.screen_view(&slides, 1, size, "");
    assert_eq!(view.elements.len(), 5);
    let texts: Vec<&str> = view
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(
        texts,
        ["Two", "One\nlines", "Two", "Four"],
        "next skips the disabled slide"
    );
    // Hidden: only the screen's elements; no slide before the first.
    screen.hide_slide = true;
    let view = screen.screen_view(&slides, 0, size, "");
    let texts: Vec<&str> = view
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["", "One\nlines", "Two"]);
    assert!(
        view.text_boxes()
            .all(|text_box| text_box.text_source.is_none())
    );
    // Only some kinds hidden (ADR-0010): the slide's text stays.
    screen.hidden_kinds = HiddenKinds {
        text: false,
        ..HiddenKinds::ALL
    };
    let view = screen.screen_view(&slides, 0, size, "");
    let texts: Vec<&str> = view
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["One\nlines", "", "One\nlines", "Two"]);
    assert_eq!(
        HiddenKinds::from_bits(HiddenKinds::ALL.bits()),
        HiddenKinds::ALL
    );
    assert_eq!(HiddenKinds::from_bits(0b1_1010).bits(), 0b1_1010);
}

#[test]
fn a_prop_comes_on_with_its_own_transition_or_a_half_second_fade() {
    use crate::designs::PROP_TRANSITION;
    use crate::transitions::{Direction, Transition, TransitionKind};
    let mut prop = Design::new("Logo");
    assert_eq!(prop.prop_transition(), PROP_TRANSITION);
    let card = Transition {
        kind: TransitionKind::Card,
        duration_ms: 1200,
        direction: Direction::Up,
    };
    prop.transition = Some(card);
    assert_eq!(prop.prop_transition(), card);
    // A block needs a slide on both faces: a prop fades instead.
    prop.transition = Some(Transition {
        kind: TransitionKind::Block,
        ..card
    });
    assert_eq!(prop.prop_transition().kind, TransitionKind::Fade);
    assert_eq!(prop.prop_transition().duration_ms, 1200);
}

#[test]
fn a_screen_hides_the_slides_elements_by_class_or_by_kind() {
    let size = SlideSize::default();
    let mut slide = Slide::from_text("Words", size);
    let mut lower_third = Element::Rectangle(Rectangle::new_on(size));
    lower_third.set_class("lower third".into());
    slide.elements.push(lower_third);
    slide.elements.push(Element::Ellipse(Ellipse::new_on(size)));
    let mut screen = Design::new("Stage");
    let kept = |screen: &Design| {
        screen
            .screen_view(std::slice::from_ref(&slide), 0, size, "")
            .elements
            .len()
    };
    assert_eq!(kept(&screen), 3);
    // By class: only that class goes; the list is kept while it's off.
    screen.hidden_classes = vec!["lower third".into(), String::new()];
    assert_eq!(kept(&screen), 3, "off");
    screen.hide_by_class = true;
    assert_eq!(
        kept(&screen),
        2,
        "the rest still shows; no class never matches"
    );
    // With by kind too: either is enough.
    screen.hide_slide = true;
    screen.hidden_kinds = HiddenKinds {
        shapes: false,
        ..HiddenKinds::ALL
    };
    assert_eq!(kept(&screen), 1, "the circle alone");
}
