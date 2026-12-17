use crate::video::max_resolution::{MaxResolution, stored_size};

#[test]
fn big_videos_shrink_to_4k_with_even_sides() {
    let uhd = MaxResolution::UHD;
    assert_eq!(stored_size(1920, 1080, uhd), (1920, 1080), "never enlarged");
    assert_eq!(stored_size(3840, 2160, uhd), (3840, 2160));
    assert_eq!(stored_size(7680, 4320, uhd), (3840, 2160));
    assert_eq!(
        stored_size(2160, 3840, uhd),
        (2160, 3840),
        "portrait 4K fits"
    );
    assert_eq!(stored_size(4096, 2160, uhd), (3840, 2026));
    let (width, height) = stored_size(5001, 3001, uhd);
    assert!(width % 2 == 0 && height % 2 == 0 && width <= 3840 && height <= 2160);
}

#[test]
fn a_smaller_limit_shrinks_more_either_way_round() {
    let limit = |lines| MaxResolution::from_lines(lines).expect("offered");
    assert_eq!(limit(1080).sides(), (1920, 1080));
    assert_eq!(limit(720).sides(), (1280, 720));
    assert_eq!(limit(480).sides(), (854, 480));
    assert_eq!(limit(1440).sides(), (2560, 1440));
    assert_eq!(stored_size(3840, 2160, limit(1080)), (1920, 1080));
    assert_eq!(stored_size(1080, 1920, limit(720)), (720, 1280), "portrait");
    assert_eq!(
        stored_size(1280, 720, limit(1080)),
        (1280, 720),
        "never enlarged"
    );
    assert_eq!(stored_size(1920, 800, limit(720)), (1280, 534));
    assert_eq!(MaxResolution::from_lines(999), None);
    assert_eq!(limit(2160).name(), "4K (2160p)");
    assert_eq!(limit(720).name(), "720p");
}
