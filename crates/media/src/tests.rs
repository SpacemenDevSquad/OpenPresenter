use super::*;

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

fn gif(frames: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let palette = [0u8, 0, 0, 255, 255, 255];
        let mut encoder = gif::Encoder::new(&mut bytes, 4, 4, &palette).expect("starts");
        encoder.set_repeat(gif::Repeat::Infinite).expect("repeats");
        // A comment extension: metadata to leave out.
        encoder
            .write_raw_extension(gif::Extension::Comment.into(), &[b"made by a camera"])
            .expect("writes a comment");
        for index in 0..frames {
            let mut frame = gif::Frame {
                width: 4,
                height: 4,
                delay: 10,
                buffer: std::borrow::Cow::Owned(vec![(index % 2) as u8; 16]),
                ..gif::Frame::default()
            };
            frame.delay = 10;
            encoder.write_frame(&frame).expect("writes a frame");
        }
    }
    bytes
}

#[test]
fn animated_gifs_stay_gifs_without_metadata() {
    let stored = import(&gif(3)).expect("imports");
    assert_eq!(stored.kind, ImageKind::Gif);
    assert_eq!((stored.width, stored.height), (4, 4));
    assert_eq!(gif_frames(&stored.bytes), 2, "still animated");
    assert!(
        !stored.bytes.windows(6).any(|chunk| chunk == b"camera"),
        "the comment is gone"
    );
    let mut decoder = gif::DecodeOptions::new()
        .read_info(Cursor::new(&stored.bytes))
        .expect("reads");
    assert_eq!(decoder.repeat(), gif::Repeat::Infinite);
    let mut count = 0;
    while let Some(frame) = decoder.read_next_frame().expect("reads a frame") {
        assert_eq!(frame.delay, 10, "timing kept");
        count += 1;
    }
    assert_eq!(count, 3);
}

#[test]
fn a_still_gif_becomes_webp() {
    let stored = import(&gif(1)).expect("imports");
    assert_eq!(stored.kind, ImageKind::WebP);
}

#[test]
fn drawings_stay_svg_without_metadata() {
    let svg = br##"<?xml version="1.0"?>
<!-- Created with an editor -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="120" height="80">
  <metadata><author>Someone</author></metadata>
  <rect inkscape:label="Box" width="120" height="80" fill="#ff0000"/>
</svg>"##;
    let stored = import(svg).expect("imports");
    assert_eq!(stored.kind, ImageKind::Svg);
    assert_eq!((stored.width, stored.height), (120, 80));
    let text = String::from_utf8(stored.bytes.clone()).expect("text");
    assert!(text.contains("<svg"));
    for gone in ["metadata", "Someone", "Created with", "inkscape"] {
        assert!(!text.contains(gone), "{gone} is left out: {text}");
    }
}

#[test]
fn other_files_are_refused() {
    assert!(matches!(
        import(b"just some text"),
        Err(MediaError::NotAPicture(_))
    ));
}

#[test]
fn heic_files_are_recognized() {
    let mut heic = vec![0, 0, 0, 24];
    heic.extend_from_slice(b"ftypheic");
    heic.extend_from_slice(&[0; 12]);
    assert!(heic::is_heic(&heic));
    assert!(!heic::is_heic(b"\x89PNG\r\n\x1a\n...."));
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

#[test]
fn something_that_isnt_a_video_is_refused() {
    let folder = std::env::temp_dir().join(format!("media-video-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join("notes.mp4");
    std::fs::write(&path, b"not really a video").expect("writes");
    assert!(matches!(
        import_video(&path, &folder.join("media"), |_| None, |_| {}),
        Err(MediaError::NotAVideo(_))
    ));
    assert!(!folder.join("media").exists(), "nothing was copied");
    let _ = std::fs::remove_dir_all(folder);
}

/// Real videos are big and often private: set `OPENPRESENTER_VIDEO_SAMPLES`
/// to a folder of them to add each to a temporary media folder (deleted
/// afterwards). Skipped when the variable isn't set (as in CI).
#[test]
fn real_videos_import_when_available() {
    let Some(samples) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
        return;
    };
    let media = std::env::temp_dir().join(format!("media-videos-{}", std::process::id()));
    let mut imported = 0;
    for entry in std::fs::read_dir(samples)
        .expect("the folder exists")
        .flatten()
    {
        let path = entry.path();
        let is_video = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                VIDEO_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            });
        if !is_video {
            continue;
        }
        let started = std::time::Instant::now();
        let stored = import_video(&path, &media, |_| None, |_| {}).expect("imports");
        eprintln!(
            "{}x{}, {} s, {} in {:.1} s",
            stored.width,
            stored.height,
            stored.duration_ms / 1000,
            stored.file,
            started.elapsed().as_secs_f32()
        );
        assert!(media.join(&stored.file).is_file());
        // The same video again is recognized, not converted twice.
        let known = stored.clone();
        let again = import_video(
            &path,
            &media,
            |source| (*source == known.source).then(|| known.clone()),
            |_| {},
        )
        .expect("imports");
        assert_eq!(again.id, stored.id);
        imported += 1;
    }
    let _ = std::fs::remove_dir_all(&media);
    assert!(imported > 0, "no videos in the folder");
}
