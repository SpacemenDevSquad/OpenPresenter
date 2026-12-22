use super::{
    index_of, ratio_name, scaled_size, sizes_from_setting, sizes_to_setting, typed_number,
};
use model::SlideSize;

fn size(width: u32, height: u32) -> SlideSize {
    SlideSize { width, height }
}

#[test]
fn a_shape_becomes_a_slide_1080_tall() {
    assert_eq!(scaled_size(16.0, 8.0), Some(size(2160, 1080)));
    assert_eq!(scaled_size(1280.0, 1024.0), Some(size(1350, 1080)));
    assert_eq!(scaled_size(2.35, 1.0), Some(size(2538, 1080)));
    assert_eq!(scaled_size(9.0, 16.0), Some(size(608, 1080)));
    assert_eq!(scaled_size(4.0, 1.0), Some(size(4320, 1080)));
    // Too stretched, or not positive.
    assert_eq!(scaled_size(5.0, 1.0), None);
    assert_eq!(scaled_size(1.0, 5.0), None);
    assert_eq!(scaled_size(1.0, 0.0), None);
    assert_eq!(scaled_size(-16.0, 9.0), None);
    assert_eq!(scaled_size(f64::INFINITY, 1.0), None);
}

#[test]
fn typed_numbers_take_a_point_or_a_comma() {
    assert_eq!(typed_number(" 16 "), Some(16.0));
    assert_eq!(typed_number("2,35"), Some(2.35));
    assert_eq!(typed_number("wide"), None);
    assert_eq!(typed_number(""), None);
}

#[test]
fn a_custom_size_is_named_by_its_shape_to_one() {
    assert_eq!(ratio_name(size(2160, 1080)), "2:1");
    assert_eq!(ratio_name(size(2538, 1080)), "2.35:1");
    assert_eq!(ratio_name(size(1350, 1080)), "1.25:1");
    assert_eq!(ratio_name(size(1920, 1080)), "1.78:1");
    assert_eq!(ratio_name(size(608, 1080)), "0.56:1");
    assert_eq!(ratio_name(size(1188, 1080)), "1.1:1");
}

#[test]
fn custom_sizes_are_saved_and_read_back() {
    let sizes = vec![size(2160, 1080), size(1350, 1080)];
    let saved = sizes_to_setting(&sizes);
    assert_eq!(saved, "2160x1080\n1350x1080");
    assert_eq!(sizes_from_setting(&saved), sizes);
    // A damaged line is left out, the rest kept.
    assert_eq!(
        sizes_from_setting("bad\n0x1080\n2160x1080\n2160x"),
        vec![size(2160, 1080)]
    );
}

#[test]
fn a_size_is_found_in_the_menu_or_shown_blank() {
    let mut sizes: Vec<(String, SlideSize)> = SlideSize::PRESETS
        .iter()
        .map(|(name, size)| (name.to_string(), *size))
        .collect();
    sizes.push(("2:1".to_string(), size(2160, 1080)));
    assert_eq!(index_of(&sizes, SlideSize::STANDARD), 2);
    assert_eq!(index_of(&sizes, size(2160, 1080)), 3);
    assert_eq!(index_of(&sizes, size(1, 1)), -1);
}
