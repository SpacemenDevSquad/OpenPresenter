use super::*;

#[test]
fn bytes_go_to_hex_and_back() {
    let bytes = [0x00, 0x0f, 0xa5, 0xff];
    assert_eq!(to_hex(&bytes), "000fa5ff");
    assert_eq!(from_hex("000fa5ff"), Some(bytes.to_vec()));
    assert_eq!(from_hex("000FA5FF"), Some(bytes.to_vec()));
    assert_eq!(from_hex(""), Some(Vec::new()));
}

#[test]
fn anything_but_hex_is_refused() {
    assert_eq!(from_hex("abc"), None);
    assert_eq!(from_hex("zz"), None);
    assert_eq!(from_hex("+1"), None);
    assert_eq!(from_hex("é1"), None);
}
