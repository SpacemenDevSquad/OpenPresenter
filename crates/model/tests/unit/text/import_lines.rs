use crate::color::Color;
use crate::designs::Design;
use crate::elements::element::Element;
use crate::frame::SlideSize;
use crate::test_support::theme_with_import_box;
use crate::text::style::TextSpan;
use crate::text::text_box::TextBox;

#[test]
fn an_import_box_shows_text_once_per_line() {
    let mut text_box = TextBox::filling(SlideSize::default(), "Hello");
    text_box.spans.push(TextSpan {
        start: 0,
        end: 5,
        weight: Some(700),
        ..Default::default()
    });
    text_box.set_import_lines(Some(3));
    assert_eq!(text_box.text, "Text\nText\nText");
    assert!(text_box.spans.is_empty());
    text_box.set_import_lines(Some(1));
    assert_eq!(text_box.text, "Text");
    text_box.set_import_lines(None);
    assert_eq!(text_box.import_lines, None);
    assert_eq!(text_box.text, "Text", "kept, to edit freely");
}

#[test]
fn a_theme_finds_its_import_box() {
    assert_eq!(theme_with_import_box(3).import_box(), Some((1, 3)));
    assert_eq!(Design::new("Empty").import_box(), None);
}

#[test]
fn imported_text_takes_the_import_box_style() {
    let theme = theme_with_import_box(2);
    let slide = theme
        .slide_with_text("Amazing grace\nHow sweet the sound")
        .expect("has an import box");
    assert_eq!(slide.elements.len(), 2, "the rest of the theme is kept");
    let Element::Text(text_box) = &slide.elements[1] else {
        panic!("the import box is a text box");
    };
    assert_eq!(text_box.text, "Amazing grace\nHow sweet the sound");
    assert_eq!(text_box.style.color, Color::rgb(0xFF, 0xD7, 0x00));
    assert!(
        text_box.spans.is_empty(),
        "the sample's styled parts are gone"
    );
    assert_eq!(text_box.import_lines, None, "slides aren't import boxes");
    assert_eq!(Design::new("Empty").slide_with_text("words"), None);
}
