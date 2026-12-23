use crate::slides::props::{PropTransition, Props};
use protocol::Command;
use std::time::{Duration, Instant};

fn show(prop: i64, display: Option<&str>) -> Command {
    Command::ShowProp {
        prop,
        design: Box::new(model::Design::new("Logo")),
        display: display.map(String::from),
    }
}

fn hide(prop: i64, display: Option<&str>) -> Command {
    Command::HideProp {
        prop,
        display: display.map(String::from),
    }
}

fn on(props: &Props, label: &str) -> bool {
    props.iter().next().is_some_and(|shown| shown.on(label))
}

#[test]
fn a_prop_shows_where_it_was_put() {
    let mut props = Props::default();
    assert!(props.apply(&show(1, Some("Front"))));
    assert!(on(&props, "Front"));
    assert!(!on(&props, "Back"));
    props.apply(&show(1, None));
    assert!(on(&props, "Back"), "every display now");
    props.apply(&hide(1, Some("Back")));
    assert!(on(&props, "Front"));
    assert!(!on(&props, "Back"), "every display but that one");
    props.apply(&hide(1, None));
    assert!(!on(&props, "Front"));
    assert!(!props.apply(&hide(9, None)), "a prop never shown");
}

#[test]
fn remove_all_props_takes_every_one_off() {
    let mut props = Props::default();
    props.apply(&show(1, None));
    props.apply(&show(2, Some("Front")));
    assert!(props.apply(&Command::HideAllProps));
    assert!(props.iter().all(|shown| !shown.on("Front")));
    assert!(
        !props.apply(&Command::HideAllProps),
        "nothing left to take off"
    );
}

#[test]
fn a_prop_comes_on_and_goes_off_from_where_it_is() {
    let start = Instant::now();
    let card = model::Transition {
        kind: model::TransitionKind::Card,
        duration_ms: 500,
        direction: model::Direction::Up,
    };
    let mut prop = PropTransition::new(1, start);
    assert_eq!(prop.amount(start), 0.0);
    prop.turn(true, card, start);
    assert_eq!(prop.transition, card);
    let half = start + Duration::from_millis(250);
    assert!((prop.amount(half) - 0.5).abs() < 0.01);
    assert!(prop.running(half));
    // Taken off halfway: it goes back from there.
    prop.turn(false, card, half);
    assert!((prop.amount(half) - 0.5).abs() < 0.01);
    assert_eq!(prop.amount(half + Duration::from_secs(1)), 0.0);
    assert!(!prop.running(half + Duration::from_secs(1)));
}

#[test]
fn a_prop_with_no_transition_cuts_on_and_off() {
    let start = Instant::now();
    let none = model::Transition {
        kind: model::TransitionKind::None,
        ..model::PROP_TRANSITION
    };
    let mut prop = PropTransition::new(1, start);
    prop.turn(true, none, start);
    assert_eq!(prop.amount(start), 1.0);
    assert!(!prop.running(start));
    prop.turn(false, none, start);
    assert_eq!(prop.amount(start), 0.0);
}

#[test]
fn a_prop_showing_a_slides_words_is_drawn_again_only_when_they_change() {
    use model::{Element, Slide, SlideSize, TextBox, TextSource};
    let size = SlideSize::default();
    let slides: Vec<Slide> = ["One", "Two", "Two"]
        .iter()
        .map(|text| Slide::from_text(*text, size))
        .collect();
    let mut props = Props::default();
    props.apply(&show(1, None));
    let plain = props.iter().next().expect("shown").clone();
    let classes = |_: &Slide| None;
    assert_eq!(
        plain.view(&slides, Some(0), None, classes),
        (None, plain.version)
    );
    // A lower third with the live slide's words.
    let mut design = model::Design::new("Lyrics");
    let mut text_box = TextBox::filling(size, "Current slide");
    text_box.text_source = Some(TextSource::CurrentSlide);
    design.slide.elements.push(Element::Text(text_box));
    props.apply(&Command::ShowProp {
        prop: 1,
        design: Box::new(design),
        display: None,
    });
    let lyrics = props.iter().next().expect("shown").clone();
    let (shown, first) = lyrics.view(&slides, Some(0), None, classes);
    let words: Vec<String> = shown
        .expect("its own look")
        .text_boxes()
        .map(|text_box| text_box.text.clone())
        .collect();
    assert_eq!(words, ["One"]);
    let (_, second) = lyrics.view(&slides, Some(1), None, classes);
    let (_, third) = lyrics.view(&slides, Some(2), None, classes);
    assert_ne!(first, second, "new words, new image");
    assert_eq!(second, third, "the same words, the same image");
    let (shown, _) = lyrics.view(&slides, None, None, classes);
    assert_eq!(
        shown
            .expect("its own look")
            .text_boxes()
            .next()
            .map(|text_box| text_box.text.as_str()),
        Some("")
    );
}

#[test]
fn a_prop_showing_song_info_shows_the_live_songs_details() {
    use model::{Element, Slide, SlideSize, TextBox, TextSource};
    let size = SlideSize::default();
    let slides = vec![Slide::from_text("Verse", size)];
    let mut design = model::Design::new("Footer");
    let mut text_box = TextBox::filling(size, "Song info");
    text_box.text_source = Some(TextSource::SongInfo);
    design.slide.elements.push(Element::Text(text_box));
    let mut props = Props::default();
    props.apply(&Command::ShowProp {
        prop: 1,
        design: Box::new(design),
        display: None,
    });
    let footer = props.iter().next().expect("shown").clone();
    let classes = |_: &Slide| None;
    let text = |live, song_info| {
        footer
            .view(&slides, live, song_info, classes)
            .0
            .expect("its own look")
            .text_boxes()
            .map(|text_box| text_box.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        text(Some(0), Some("John Newton\nCCLI Song # 22025")),
        ["John Newton\nCCLI Song # 22025"]
    );
    assert_eq!(text(None, None), [""], "nothing live");
}

#[test]
fn a_prop_changed_by_class_gets_a_new_look() {
    use model::{Element, SlideSize, TextBox};
    let mut design = model::Design::new("Lower third");
    let mut text_box = TextBox::filling(SlideSize::default(), "Name");
    text_box.class = "name".into();
    design.slide.elements.push(Element::Text(text_box));
    let mut props = Props::default();
    props.apply(&Command::ShowProp {
        prop: 1,
        design: Box::new(design),
        display: None,
    });
    let prop = props.iter().next().expect("shown").clone();
    let mut classes = crate::slides::classes::ClassChanges::default();
    let (_, before) = prop.view(&[], None, None, |slide| classes.apply_to(slide));
    assert_eq!(before, prop.version);
    classes.set_text("name", "Pastor Sam");
    let (shown, after) = prop.view(&[], None, None, |slide| classes.apply_to(slide));
    assert_ne!(after, before);
    assert_eq!(
        shown
            .expect("changed")
            .text_boxes()
            .next()
            .map(|text_box| text_box.text.as_str()),
        Some("Pastor Sam")
    );
    classes.set_hidden("name", true);
    let (_, hidden) = prop.view(&[], None, None, |slide| classes.apply_to(slide));
    assert_ne!(hidden, after, "hiding it changes its look too");
}
