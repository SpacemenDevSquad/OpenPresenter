use crate::controller::media::videos::converting::conversion_details;
use crate::controller::media::videos::settings::format_size;

#[test]
fn sizes_read_like_a_file_manager() {
    assert_eq!(format_size(0), "0 bytes");
    assert_eq!(format_size(820_000), "820 KB");
    assert_eq!(format_size(1_400_000_000), "1.4 GB");
    assert_eq!(format_size(942_181_344), "942 MB");
}

#[test]
fn the_details_say_how_far_it_is() {
    assert_eq!(
        conversion_details("Intro.mov", 0.2, 1, 2),
        "Converting Intro.mov  \nProgress: 20%  \nConverted: 1 of 2 videos"
    );
    assert_eq!(
        conversion_details("Intro.mov", 0.0, 0, 1),
        "Converting Intro.mov  \nProgress: 0%  \nConverted: 0 of 1 video"
    );
}
