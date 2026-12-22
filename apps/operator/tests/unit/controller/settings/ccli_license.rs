use crate::controller::settings::ccli_license::parse_license;

#[test]
fn a_license_number_is_digits_and_empty_clears_it() {
    assert_eq!(parse_license("1234567"), Some(Some(1234567)));
    assert_eq!(parse_license(" # 123 4567 "), Some(Some(1234567)));
    assert_eq!(parse_license(""), Some(None));
    assert_eq!(parse_license("   "), Some(None));
    assert_eq!(parse_license("12a4"), None);
    assert_eq!(parse_license("99999999999"), None, "too big");
}
