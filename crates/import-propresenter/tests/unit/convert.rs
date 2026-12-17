use crate::convert::size::deck_size;
use crate::convert::text_style::{family_of, font_of, weight_of};
use model::SlideSize;

#[test]
fn family_names_come_from_postscript_names() {
    assert_eq!(family_of("HelveticaNeue"), "Helvetica Neue");
    assert_eq!(family_of("TimesNewRomanPSMT"), "Times New Roman");
    assert_eq!(family_of("ArialMT"), "Arial");
    assert_eq!(family_of("Montserrat"), "Montserrat");
    assert_eq!(
        font_of(Some("HelveticaNeue-BoldItalic"), None),
        (Some("Helvetica Neue".into()), 700, true)
    );
    assert_eq!(
        font_of(Some("Georgia"), None),
        (Some("Georgia".into()), 400, false)
    );
}

#[test]
fn weights_come_from_face_names() {
    assert_eq!(weight_of("Bold"), 700);
    assert_eq!(weight_of("SemiboldItalic"), 600);
    assert_eq!(weight_of("Light"), 300);
    assert_eq!(weight_of("UltraLight"), 200);
    assert_eq!(weight_of(""), 400);
    assert_eq!(weight_of("Medium"), 500);
}

#[test]
fn decks_get_the_preset_nearest_the_slide_shape() {
    let size = |width, height| SlideSize { width, height };
    assert_eq!(deck_size(size(1920, 1080)), SlideSize::WIDESCREEN);
    assert_eq!(deck_size(size(1280, 720)), SlideSize::WIDESCREEN);
    assert_eq!(deck_size(size(1024, 768)), SlideSize::STANDARD);
    assert_eq!(deck_size(size(1920, 1200)), SlideSize::WIDE);
}
