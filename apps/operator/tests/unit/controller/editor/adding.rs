use crate::controller::editor::adding::{has_import_box, with_one_import_box};
use model::{Element, SlideSize, TextBox};

/// Regression: pasting a theme's import box made a second one.
#[test]
fn pasting_keeps_one_import_box() {
    let import_box = || {
        let mut text_box = TextBox::filling(SlideSize::default(), "");
        text_box.set_import_lines(Some(3));
        Element::Text(text_box)
    };
    let is_import_box = |element: &Element| matches!(element, Element::Text(text_box) if text_box.import_lines.is_some());
    // Into a theme that already has one: the copy is an ordinary box.
    let pasted = with_one_import_box([import_box()].into_iter(), false);
    assert!(!is_import_box(&pasted[0]));
    // Into a theme without one: the first copy stays one.
    let pasted = with_one_import_box([import_box(), import_box()].into_iter(), true);
    assert!(is_import_box(&pasted[0]));
    assert!(!is_import_box(&pasted[1]));
    assert!(has_import_box(&pasted));
}
