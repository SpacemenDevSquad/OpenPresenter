use crate::pictures::heic;

#[test]
fn heic_files_are_recognized() {
    let mut heic = vec![0, 0, 0, 24];
    heic.extend_from_slice(b"ftypheic");
    heic.extend_from_slice(&[0; 12]);
    assert!(heic::is_heic(&heic));
    assert!(!heic::is_heic(b"\x89PNG\r\n\x1a\n...."));
}
