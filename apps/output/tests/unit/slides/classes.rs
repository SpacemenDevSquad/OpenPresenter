use crate::slides::classes::ClassChanges;
use model::{Element, Screen, SlideSize, TextBox};

fn screen() -> Screen {
    let mut screen = Screen::new("Front");
    let mut title = TextBox::filling(SlideSize::default(), "Welcome");
    title.class = "title".into();
    let mut logo = TextBox::filling(SlideSize::default(), "Logo");
    logo.class = "logo".into();
    let plain = TextBox::filling(SlideSize::default(), "Plain");
    screen.slide.elements = vec![
        Element::Text(title),
        Element::Text(logo),
        Element::Text(plain),
    ];
    screen
}

#[test]
fn classes_change_text_and_hide_elements() {
    let mut changes = ClassChanges::default();
    assert!(changes.set_text("title", "Good morning"));
    assert!(!changes.set_text("title", "Good morning"), "already");
    assert!(changes.set_hidden("logo", true));
    let changed = changes.apply(&screen());
    let texts: Vec<&str> = changed
        .slide
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["Good morning", "Logo", "Plain"]);
    assert!(changed.slide.elements[1].hidden(), "the logo is hidden");
    assert!(!changed.slide.elements[2].hidden(), "no class: untouched");
    assert!(changes.set_hidden("logo", false));
    assert!(!changes.apply(&screen()).slide.elements[1].hidden());
}

#[test]
fn slides_change_by_class_too_and_others_are_left_alone() {
    let mut changes = ClassChanges::default();
    changes.set_text("title", "Good morning");
    let changed = screen().slide;
    let plain = model::Slide::from_text("Words", SlideSize::default());
    assert_eq!(changes.apply_to(&plain), None, "no class of it changed");
    let slide = changes.apply_to(&changed).expect("its title changed");
    assert_eq!(
        slide
            .text_boxes()
            .next()
            .map(|text_box| text_box.text.as_str()),
        Some("Good morning")
    );
    let all = changes.apply_to_all(&[plain.clone(), changed]);
    assert_eq!(all[0], plain);
    assert_eq!(all[1], slide);
}
