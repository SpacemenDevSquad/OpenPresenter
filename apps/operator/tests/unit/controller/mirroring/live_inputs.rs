//! A Live Input's preview, sent from the master to a mirror: how often,
//! and as what.

use super::{PreviewPacer, jpeg_from_rgba, rgba_from_jpeg};
use std::time::{Duration, Instant};

#[test]
fn pictures_go_five_times_a_second() {
    let mut pacer = PreviewPacer::default();
    let start = Instant::now();
    // A camera's 30 pictures in a second.
    let sent = (0..30)
        .filter(|frame| pacer.picture_due(start + Duration::from_millis(frame * 1000 / 30)))
        .count();
    assert_eq!(sent, 5);
}

#[test]
fn a_level_sent_is_the_loudest_since_the_last() {
    let mut pacer = PreviewPacer::default();
    let start = Instant::now();
    assert_eq!(pacer.level(0.0, start), Some(0));
    assert_eq!(pacer.level(0.9, start + Duration::from_millis(30)), None);
    assert_eq!(pacer.level(0.2, start + Duration::from_millis(60)), None);
    assert_eq!(
        pacer.level(0.1, start + Duration::from_millis(100)),
        Some(230)
    );
    // The loudest starts over once sent.
    assert_eq!(
        pacer.level(0.0, start + Duration::from_millis(200)),
        Some(0)
    );
}

#[test]
fn a_picture_comes_back_from_its_jpeg_close_to_what_it_was() {
    let (width, height) = (320, 180);
    let rgba: Vec<u8> = (0..width * height)
        .flat_map(|pixel| {
            let shade = (pixel % width * 255 / width) as u8;
            [shade, 128, 255 - shade, 255]
        })
        .collect();
    let jpeg = jpeg_from_rgba(width, height, &rgba).expect("a JPEG");
    assert!(jpeg.len() < rgba.len() / 10, "{} bytes", jpeg.len());
    let (back_width, back_height, back) = rgba_from_jpeg(&jpeg).expect("read back");
    assert_eq!((back_width, back_height), (width, height));
    let off = rgba
        .iter()
        .zip(&back)
        .map(|(before, after)| before.abs_diff(*after) as u64)
        .sum::<u64>()
        / rgba.len() as u64;
    assert!(off < 4, "off by {off} on average");
}

#[test]
fn a_picture_of_the_wrong_size_makes_no_jpeg() {
    assert!(jpeg_from_rgba(4, 4, &[0; 12]).is_none());
}
