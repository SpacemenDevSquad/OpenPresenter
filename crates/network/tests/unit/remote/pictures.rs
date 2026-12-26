use super::*;

#[test]
fn base64_is_what_browsers_read() {
    let written: Vec<String> = ["", "M", "Ma", "Man", "Many hands"]
        .iter()
        .map(|text| base64(text.as_bytes()))
        .collect();
    assert_eq!(written, ["", "TQ==", "TWE=", "TWFu", "TWFueSBoYW5kcw=="]);
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
}

#[test]
fn pictures_become_jpegs_and_wrong_sizes_nothing() {
    // Red, then see-through (black once laid over black).
    let pixels = [255, 0, 0, 255, 0, 0, 0, 0];
    let jpeg = jpeg_base64(2, 1, &pixels).expect("a picture");
    // Every JPEG starts with FF D8 FF.
    assert!(jpeg.starts_with("/9j/"), "{jpeg}");
    assert_eq!(jpeg_base64(3, 1, &pixels), None);
    assert_eq!(jpeg_base64(0, 0, &[]), None);
}
