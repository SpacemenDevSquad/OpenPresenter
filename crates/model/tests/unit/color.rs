use crate::color::Color;

#[test]
fn colors_read_and_write_hex() {
    assert_eq!(Color::rgb(0x3B, 0x6B, 0xFF).to_hex(), "#3B6BFF");
    assert_eq!(Color::rgba(0x3B, 0x6B, 0xFF, 0x80).to_hex(), "#3B6BFF80");
    assert_eq!(
        Color::from_hex(" #3b6bff "),
        Some(Color::rgb(0x3B, 0x6B, 0xFF))
    );
    assert_eq!(
        Color::from_hex("3b6bff80"),
        Some(Color::rgba(0x3B, 0x6B, 0xFF, 0x80))
    );
    assert_eq!(Color::from_hex("FFFFFF"), Some(Color::WHITE));
    assert_eq!(Color::from_hex("#FFF"), None);
    assert_eq!(Color::from_hex("#FFFFFFF"), None);
    assert_eq!(Color::from_hex("#GGGGGG"), None);
    assert_eq!(Color::from_hex("#ÄÄÄ"), None);
}
