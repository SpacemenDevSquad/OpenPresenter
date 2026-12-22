use crate::controller::media::folders::format_size;

#[test]
fn sizes_read_like_a_file_manager() {
    assert_eq!(format_size(0), "0 bytes");
    assert_eq!(format_size(820_000), "820 KB");
    assert_eq!(format_size(1_400_000_000), "1.4 GB");
    assert_eq!(format_size(942_181_344), "942 MB");
}
