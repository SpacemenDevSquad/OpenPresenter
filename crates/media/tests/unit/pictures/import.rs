use crate::error::MediaError;
use crate::pictures::import::{import, import_file, import_rgba};
use crate::test_support::gif;
use model::{ImageId, ImageKind, StoredImage};
use std::io::Cursor;

/// A photo-like picture: smooth colors with noise (many colors).
fn photo(width: u32, height: u32) -> image::RgbImage {
    image::RgbImage::from_fn(width, height, |x, y| {
        let noise = ((x * 7919 + y * 104_729) % 23) as u8;
        image::Rgb([
            (x % 256) as u8 ^ noise,
            (y % 256) as u8,
            ((x + y) % 256) as u8 ^ noise,
        ])
    })
}

fn encoded(picture: &image::DynamicImage, format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut bytes), format)
        .expect("encodes");
    bytes
}

fn decoded(stored: &StoredImage) -> image::DynamicImage {
    image::load_from_memory(&stored.bytes).expect("the stored picture reads back")
}

#[test]
fn photos_become_lossy_webp() {
    let png = encoded(&photo(400, 300).into(), image::ImageFormat::Png);
    let stored = import(&png).expect("imports");
    assert_eq!(stored.kind, ImageKind::WebP);
    assert_eq!((stored.width, stored.height), (400, 300));
    assert!(stored.bytes.starts_with(b"RIFF") && &stored.bytes[8..12] == b"WEBP");
    assert_eq!(&stored.bytes[12..16], b"VP8 ", "lossy");
    assert!(stored.bytes.len() < png.len(), "smaller than the PNG");
    assert_eq!(stored.id, ImageId::of(&stored.bytes));
    assert_eq!(decoded(&stored).width(), 400);
}

#[test]
fn flat_graphics_are_kept_lossless_when_smaller() {
    let logo = image::RgbaImage::from_fn(300, 200, |x, _| {
        if x < 150 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 0])
        }
    });
    let stored = import(&encoded(&logo.into(), image::ImageFormat::Png)).expect("imports");
    assert_eq!(stored.kind, ImageKind::WebP);
    assert!(
        stored.bytes.windows(4).any(|chunk| chunk == b"VP8L"),
        "lossless"
    );
    let back = decoded(&stored).to_rgba8();
    assert_eq!(back.get_pixel(10, 10).0, [255, 0, 0, 255]);
    assert_eq!(
        back.get_pixel(200, 10).0[3],
        0,
        "see-through stays see-through"
    );
}

#[test]
fn raw_pixels_are_stored_as_webp() {
    let picture = photo(200, 100);
    let rgba = image::DynamicImage::from(picture).to_rgba8().into_raw();
    let stored = import_rgba(200, 100, rgba).expect("stores");
    assert_eq!(stored.kind, ImageKind::WebP);
    assert_eq!((stored.width, stored.height), (200, 100));
    assert!(matches!(
        import_rgba(200, 100, vec![0; 10]),
        Err(MediaError::Convert(_))
    ));
}

#[test]
fn big_pictures_shrink_to_fit_4k() {
    let jpeg = encoded(&photo(4200, 300).into(), image::ImageFormat::Jpeg);
    let stored = import(&jpeg).expect("imports");
    assert_eq!((stored.width, stored.height), (3840, 274));
    let tall = encoded(&photo(300, 4200).into(), image::ImageFormat::Jpeg);
    let stored = import(&tall).expect("imports");
    assert_eq!((stored.width, stored.height), (274, 3840));
    let small = encoded(&photo(100, 80).into(), image::ImageFormat::Jpeg);
    assert_eq!(
        import(&small).expect("imports").width,
        100,
        "never enlarged"
    );
}

#[test]
fn a_still_gif_becomes_webp() {
    let stored = import(&gif(1)).expect("imports");
    assert_eq!(stored.kind, ImageKind::WebP);
}

#[test]
fn other_files_are_refused() {
    assert!(matches!(
        import(b"just some text"),
        Err(MediaError::NotAPicture(_))
    ));
}

/// Real pictures can't always be committed: set
/// `OPENPRESENTER_IMAGE_SAMPLES` to a folder of pictures to import every
/// one. Skipped when the variable isn't set (as in CI).
#[test]
fn real_sample_pictures_import_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_IMAGE_SAMPLES") else {
        return;
    };
    let mut imported = 0;
    for entry in std::fs::read_dir(folder)
        .expect("the folder exists")
        .flatten()
    {
        let path = entry.path();
        let Ok(stored) = import_file(&path) else {
            continue;
        };
        eprintln!(
            "{}: {:?} {}x{}, {} bytes",
            path.display(),
            stored.kind,
            stored.width,
            stored.height,
            stored.bytes.len()
        );
        imported += 1;
    }
    assert!(imported > 0, "no pictures imported");
}
