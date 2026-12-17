use crate::controller::settings::ui_theme::place_of;

#[test]
fn saved_themes_are_found_and_unknown_ones_ignored() {
    assert_eq!(place_of("violet"), Some(0));
    assert_eq!(place_of("dark"), Some(1));
    assert_eq!(place_of("orange"), Some(2));
    assert_eq!(place_of("mauve"), None);
}
