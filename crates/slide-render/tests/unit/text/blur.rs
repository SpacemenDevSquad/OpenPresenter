use crate::text::blur::{blur, enlarge_row, reach, shrink};

#[test]
fn a_dot_spreads_evenly_and_keeps_its_ink() {
    let (width, height) = (61, 41);
    let mut pixels = vec![0u8; width * height];
    for y in 18..23 {
        for x in 28..33 {
            pixels[y * width + x] = 255;
        }
    }
    let before: u32 = pixels.iter().map(|&value| u32::from(value)).sum();
    blur(&mut pixels, width, height, 8.0);
    let after: u32 = pixels.iter().map(|&value| u32::from(value)).sum();
    assert!(after.abs_diff(before) < before / 10, "{before} {after}");
    let at = |x: usize, y: usize| pixels[y * width + x];
    // The same on every side, and fainter farther out.
    for step in 0..18 {
        assert!(at(30 + step, 20).abs_diff(at(30 - step, 20)) <= 1);
        assert!(at(30, 20 + step).abs_diff(at(30 + step, 20)) <= 1);
        assert!(at(30 + step, 20) >= at(31 + step, 20));
    }
    // Nothing farther than it says.
    assert_eq!(at(33 + reach(8.0), 20), 0);
    assert!(at(37, 20) > 0);
}

#[test]
fn no_blur_changes_nothing_and_any_size_works() {
    let mut pixels: Vec<u8> = (0..30).collect();
    let sharp = pixels.clone();
    blur(&mut pixels, 6, 5, 0.0);
    assert_eq!(pixels, sharp);
    // Far wider than the image.
    blur(&mut pixels, 6, 5, 400.0);
    blur(&mut [], 0, 5, 3.0);
    let mut line = vec![255; 7];
    blur(&mut line, 7, 1, 2.0);
}

#[test]
fn shrinking_averages_blocks() {
    let pixels = [0, 100, 8, 8, 100, 200, 8, 8];
    assert_eq!(shrink(&pixels, 4, 2), [100, 8]);
    assert_eq!(shrink(&pixels, 4, 1), pixels);
}

#[test]
fn enlarging_is_smooth_and_in_place() {
    // Two small pixels, four times larger.
    let mut row = [0; 8];
    enlarge_row(&[0, 200], (2, 1), 4, (0, 0), &mut row);
    assert_eq!(row, [0, 0, 25, 75, 125, 175, 200, 200]);
    let mut part = [0; 3];
    enlarge_row(&[0, 200], (2, 1), 4, (3, 2), &mut part);
    assert_eq!(part, [75, 125, 175]);
    let mut same = [0; 2];
    enlarge_row(&[1, 2, 3, 4], (2, 2), 1, (0, 1), &mut same);
    assert_eq!(same, [3, 4]);
}
