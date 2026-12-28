use super::*;

#[test]
fn colors_read_back_as_written() {
    for color in PALETTE {
        assert_eq!(color_from_hex(&color_to_hex(color)), Some(color));
    }
}

#[test]
fn text_that_is_not_a_color_is_none() {
    for text in ["", "#12345", "123456", "#12345g", "#1234567", "#ééé"] {
        assert_eq!(color_from_hex(text), None, "{text}");
    }
}

#[test]
fn a_color_is_sent_as_one_number() {
    assert_eq!(
        color_to_number(Color::from_rgb_u8(0x12, 0x34, 0x56)),
        0x12_3456
    );
}

#[test]
fn a_color_comes_back_from_its_number() {
    for color in PALETTE {
        assert_eq!(color_from_number(color_to_number(color)), color);
    }
}

#[test]
fn initials_are_the_first_letters_of_two_words() {
    assert_eq!(initials("sound booth"), "SB");
    assert_eq!(initials("Peter's MacBook Pro"), "PM");
    assert_eq!(initials("  Studio  "), "S");
    assert_eq!(initials("(Front) iMac"), "FI");
    assert_eq!(initials(""), "");
}
