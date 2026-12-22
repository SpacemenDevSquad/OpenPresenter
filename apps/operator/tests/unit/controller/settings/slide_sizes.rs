use super::{index_of, scaled_size, sizes_from_setting, sizes_to_setting, typed_size};
use model::SlideSize;

fn size(width: u32, height: u32) -> SlideSize {
    SlideSize { width, height }
}

#[test]
fn a_typed_ratio_or_resolution_becomes_a_slide_1080_tall() {
    assert_eq!(
        typed_size("16:8"),
        Some(("16:8".to_string(), size(2160, 1080)))
    );
    assert_eq!(
        typed_size(" 1920x1080 "),
        Some(("1920×1080".to_string(), size(1920, 1080)))
    );
    assert_eq!(
        typed_size("3840 X 1080"),
        Some(("3840×1080".to_string(), size(3840, 1080)))
    );
    assert_eq!(
        typed_size("1280×1024"),
        Some(("1280×1024".to_string(), size(1350, 1080)))
    );
    assert_eq!(
        typed_size("2.35:1"),
        Some(("2.35:1".to_string(), size(2538, 1080)))
    );
    // Tall is fine too.
    assert_eq!(
        typed_size("9:16").map(|(_, size)| size),
        Some(size(608, 1080))
    );
}

#[test]
fn nonsense_and_extreme_shapes_are_not_sizes() {
    for text in [
        "", "16", "16:", ":9", "a:b", "0:9", "-16:9", "16:9:1", "5:1", "1:5", "inf:1",
    ] {
        assert_eq!(typed_size(text), None, "{text}");
    }
    assert_eq!(scaled_size(4.0, 1.0), Some(size(4320, 1080)));
    assert_eq!(scaled_size(1.0, 0.0), None);
}

#[test]
fn custom_sizes_are_saved_and_read_back() {
    let sizes = vec![
        ("16:8".to_string(), size(2160, 1080)),
        ("Front [Output 2] (1920×1200)".to_string(), size(1728, 1080)),
    ];
    let saved = sizes_to_setting(&sizes);
    assert_eq!(
        saved,
        "2160x1080 16:8\n1728x1080 Front [Output 2] (1920×1200)"
    );
    assert_eq!(sizes_from_setting(&saved), sizes);
    // A damaged line is left out, the rest kept.
    assert_eq!(
        sizes_from_setting("bad\n0x1080 Zero\n2160x1080 16:8\n2160x1080"),
        vec![("16:8".to_string(), size(2160, 1080))]
    );
}

#[test]
fn a_size_is_found_in_the_menu_or_shown_blank() {
    let mut sizes: Vec<(String, SlideSize)> = SlideSize::PRESETS
        .iter()
        .map(|(name, size)| (name.to_string(), *size))
        .collect();
    sizes.push(("16:8".to_string(), size(2160, 1080)));
    assert_eq!(index_of(&sizes, SlideSize::STANDARD), 2);
    assert_eq!(index_of(&sizes, size(2160, 1080)), 3);
    assert_eq!(index_of(&sizes, size(1, 1)), -1);
}
