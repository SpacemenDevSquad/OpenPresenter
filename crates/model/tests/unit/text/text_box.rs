use crate::color::Color;
use crate::frame::SlideSize;
use crate::text::style::TextSpan;
use crate::text::text_box::TextBox;

fn bold(start: usize, end: usize) -> TextSpan {
    TextSpan {
        start,
        end,
        weight: Some(700),
        ..TextSpan::default()
    }
}

#[test]
fn a_text_box_splits_and_joins_with_its_styling() {
    let size = SlideSize::default();
    let mut text_box = TextBox::filling(size, "Amazing grace\nHow sweet");
    // "grace" and "How" are bold.
    text_box.spans = vec![bold(8, 13), bold(14, 17)];
    let after = text_box.clone().split_off(14);
    let mut before = text_box.clone();
    before.split_off(14);
    assert_eq!(before.text, "Amazing grace\n");
    assert_eq!(before.spans, [bold(8, 13)]);
    assert_eq!(after.text, "How sweet");
    assert_eq!(after.spans, [bold(0, 3)]);
    // A split inside a styled part splits it too.
    let mut middle = text_box.clone();
    let rest = middle.split_off(10);
    assert_eq!(middle.spans, [bold(8, 10)]);
    assert_eq!(rest.spans[0], bold(0, 3));
    // Joined again, on a new line.
    let mut joined = TextBox::filling(size, "Amazing grace");
    joined.spans = vec![bold(8, 13)];
    joined.append(&after);
    assert_eq!(joined.text, "Amazing grace\nHow sweet");
    assert_eq!(joined.spans, [bold(8, 13), bold(14, 17)]);
    // Past the end, or inside a character: the nearest boundary.
    let mut accented = TextBox::filling(size, "é");
    assert_eq!(accented.split_off(1).text, "é");
    assert_eq!(accented.text, "");
}

#[test]
fn all_caps_shows_capitals_and_keeps_the_typed_text() {
    let mut text_box = TextBox::filling(SlideSize::default(), "Amazing grace");
    assert_eq!(text_box.shown_text(), "Amazing grace");
    text_box.style.all_caps = true;
    assert_eq!(text_box.shown_text(), "AMAZING GRACE");
    assert_eq!(text_box.text, "Amazing grace");
}

#[test]
fn older_saved_text_boxes_still_load() {
    // A text box as stored before backgrounds and all caps existed.
    let json = r#"{"frame":{"x":0,"y":0,"width":10,"height":10},"text":"Hi","style":{"font_family":"Noto Sans","font_size":40,"autosize":false,"weight":400,"italic":false,"underline":false,"strikethrough":false,"color":{"red":255,"green":255,"blue":255,"alpha":255},"alignment":"Center"}}"#;
    let text_box: TextBox = serde_json::from_str(json).expect("loads");
    assert!(!text_box.style.all_caps);
    assert_eq!(text_box.fill, Color::transparent());
    assert_eq!(text_box.stroke_width, 0);
}
