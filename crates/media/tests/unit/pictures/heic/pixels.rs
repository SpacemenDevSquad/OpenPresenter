use super::{Colors, Turn, apply, place};
use gstreamer_video as gst_video;
use image::{Rgba, RgbaImage};

/// A 2 × 2 I420 frame of one color.
fn frame_of(luma: u8, blue: u8, red: u8) -> (gst_video::VideoInfo, gstreamer::Buffer) {
    gstreamer::init().unwrap();
    let info = gst_video::VideoInfo::builder(gst_video::VideoFormat::I420, 2, 2)
        .build()
        .unwrap();
    let mut bytes = vec![0; info.size()];
    let (luma_at, blue_at, red_at) = (info.offset()[0], info.offset()[1], info.offset()[2]);
    for row in 0..2 {
        let start = luma_at + row * info.stride()[0] as usize;
        bytes[start..start + 2].fill(luma);
    }
    bytes[blue_at] = blue;
    bytes[red_at] = red;
    (info, gstreamer::Buffer::from_slice(bytes))
}

fn color_of(luma: u8, blue: u8, red: u8, colors: Colors) -> [u8; 4] {
    let (info, buffer) = frame_of(luma, blue, red);
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(&buffer, &info).unwrap();
    let mut picture = RgbaImage::new(2, 2);
    place(&frame, colors, &mut picture, 0, 0).unwrap();
    picture.get_pixel(1, 1).0
}

fn close(found: [u8; 4], wanted: [u8; 4]) -> bool {
    found.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn full_range_colors_are_converted() {
    let full = Colors {
        matrix: 6,
        full_range: true,
    };
    assert!(close(color_of(255, 128, 128, full), [255, 255, 255, 255]));
    assert!(close(color_of(0, 128, 128, full), [0, 0, 0, 255]));
    // Pure red in BT.601: Y 76, Cb 85, Cr 255.
    assert!(close(color_of(76, 85, 255, full), [254, 0, 0, 255]));
}

#[test]
fn limited_range_colors_are_stretched() {
    let limited = Colors {
        matrix: 1,
        full_range: false,
    };
    assert!(close(
        color_of(235, 128, 128, limited),
        [255, 255, 255, 255]
    ));
    assert!(close(color_of(16, 128, 128, limited), [0, 0, 0, 255]));
}

#[test]
fn tiles_past_the_edge_are_cut_off() {
    let (info, buffer) = frame_of(255, 128, 128);
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(&buffer, &info).unwrap();
    let mut picture = RgbaImage::new(3, 3);
    let colors = Colors {
        matrix: 6,
        full_range: true,
    };
    place(&frame, colors, &mut picture, 2, 2).unwrap();
    assert_eq!(picture.get_pixel(2, 2).0[0], 255);
    assert_eq!(picture.get_pixel(1, 1).0, [0, 0, 0, 0]);
}

/// A 3 × 2 picture whose pixels are numbered 1 to 6, row by row.
fn numbered() -> RgbaImage {
    RgbaImage::from_fn(3, 2, |x, y| Rgba([(1 + x + 3 * y) as u8, 0, 0, 255]))
}

fn numbers(picture: &RgbaImage) -> Vec<u8> {
    picture.pixels().map(|pixel| pixel.0[0]).collect()
}

#[test]
fn rotations_turn_anticlockwise() {
    let quarter = apply(numbered(), Turn::Rotate(1));
    assert_eq!(quarter.dimensions(), (2, 3));
    assert_eq!(numbers(&quarter), [3, 6, 2, 5, 1, 4]);
    assert_eq!(
        numbers(&apply(numbered(), Turn::Rotate(2))),
        [6, 5, 4, 3, 2, 1]
    );
    assert_eq!(
        numbers(&apply(numbered(), Turn::Rotate(3))),
        [4, 1, 5, 2, 6, 3]
    );
}

#[test]
fn mirrors_flip_either_way() {
    let sideways = Turn::Mirror {
        top_to_bottom: false,
    };
    let upside_down = Turn::Mirror {
        top_to_bottom: true,
    };
    assert_eq!(numbers(&apply(numbered(), sideways)), [3, 2, 1, 6, 5, 4]);
    assert_eq!(numbers(&apply(numbered(), upside_down)), [4, 5, 6, 1, 2, 3]);
}

#[test]
fn crops_keep_the_clean_aperture() {
    let centered = Turn::Crop {
        width: 1.0,
        height: 2.0,
        horizontal: 0.0,
        vertical: 0.0,
    };
    assert_eq!(numbers(&apply(numbered(), centered)), [2, 5]);
    let right = Turn::Crop {
        width: 1.0,
        height: 1.0,
        horizontal: 1.0,
        vertical: 0.5,
    };
    assert_eq!(numbers(&apply(numbered(), right)), [6]);
    let too_big = Turn::Crop {
        width: 9.0,
        height: 1.0,
        horizontal: 0.0,
        vertical: 0.0,
    };
    assert_eq!(apply(numbered(), too_big).dimensions(), (3, 2));
}

#[test]
fn ten_bit_colors_are_converted() {
    gstreamer::init().unwrap();
    let info = gst_video::VideoInfo::builder(gst_video::VideoFormat::I42010le, 2, 2)
        .build()
        .unwrap();
    let mut bytes = vec![0; info.size()];
    let sample = |bytes: &mut Vec<u8>, at: usize, value: u16| {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    };
    for row in 0..2 {
        for column in 0..2 {
            let at = info.offset()[0] + row * info.stride()[0] as usize + column * 2;
            sample(&mut bytes, at, 1023);
        }
    }
    sample(&mut bytes, info.offset()[1], 512);
    sample(&mut bytes, info.offset()[2], 512);
    let buffer = gstreamer::Buffer::from_slice(bytes);
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(&buffer, &info).unwrap();
    let mut picture = RgbaImage::new(2, 2);
    let colors = Colors {
        matrix: 9,
        full_range: true,
    };
    place(&frame, colors, &mut picture, 0, 0).unwrap();
    assert!(close(picture.get_pixel(1, 0).0, [255, 255, 255, 255]));
}
