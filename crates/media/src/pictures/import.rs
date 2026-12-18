//! Adding a picture.

use crate::error::MediaError;
use crate::pictures::gif::{animated_gif, gif_frames};
use crate::pictures::heic;
use crate::pictures::svg::{is_svg, svg};
use model::{ImageId, ImageKind, StoredImage};
use std::io::Cursor;
use std::path::Path;

/// The largest picture kept, either way round: 4K.
const LONG_SIDE: u32 = 3840;

const SHORT_SIDE: u32 = 2160;

/// Quality of lossy WebP (0–100): looks the same as the original on a
/// projector, and is smallest (the owner's choice).
const WEBP_QUALITY: f32 = 85.0;

/// A picture with at most this many colors is a graphic (logo, drawing,
/// screenshot): it is also tried lossless, which keeps its sharp edges and
/// is often smaller.
const GRAPHIC_COLORS: usize = 4096;

/// File extensions the Add Image dialog offers.
pub const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "svg", "heic", "heif",
];

/// Reads and converts a picture file.
pub fn import_file(path: &Path) -> Result<StoredImage, MediaError> {
    let bytes = std::fs::read(path).map_err(|source| MediaError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    import(&bytes)
}

/// Converts a picture's bytes into what is stored (see the crate docs).
pub fn import(bytes: &[u8]) -> Result<StoredImage, MediaError> {
    if bytes.starts_with(b"GIF8") && gif_frames(bytes) > 1 {
        return animated_gif(bytes);
    }
    if is_svg(bytes) {
        return svg(bytes);
    }
    if heic::is_heic(bytes) {
        return webp_of(fit_4k(heic::read(bytes)?).to_rgba8());
    }
    still(bytes)
}

/// A stored picture from its final bytes.
pub(crate) fn stored(kind: ImageKind, width: u32, height: u32, bytes: Vec<u8>) -> StoredImage {
    StoredImage {
        id: ImageId::of(&bytes),
        kind,
        width,
        height,
        bytes,
    }
}

fn still(bytes: &[u8]) -> Result<StoredImage, MediaError> {
    use image::ImageDecoder;
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| MediaError::NotAPicture(error.to_string()))?;
    if reader.format().is_none() {
        return Err(MediaError::NotAPicture("unknown file type".into()));
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|error| MediaError::NotAPicture(error.to_string()))?;
    // Phones store pictures sideways with a note to turn them: turn them
    // now, since the note (metadata) is left out.
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder)
        .map_err(|error| MediaError::NotAPicture(error.to_string()))?;
    picture.apply_orientation(orientation);
    webp_of(fit_4k(picture).to_rgba8())
}

/// Stores a picture given as straight RGBA pixels (`width * height * 4`
/// bytes), such as a drawn PowerPoint slide (ADR-0008): shrunk to fit 4K
/// and encoded as WebP like any other still picture.
pub fn import_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Result<StoredImage, MediaError> {
    let picture = image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| MediaError::Convert("the pixels don't match the size".into()))?;
    webp_of(fit_4k(picture.into()).to_rgba8())
}

/// A still picture as WebP: lossy, or lossless when smaller.
fn webp_of(rgba: image::RgbaImage) -> Result<StoredImage, MediaError> {
    let (width, height) = rgba.dimensions();
    let opaque = rgba.pixels().all(|pixel| pixel[3] == 255);

    let lossy = encode_webp(&rgba, opaque, false)?;
    let best = if is_graphic(&rgba) {
        let lossless = encode_webp(&rgba, opaque, true)?;
        if lossless.len() < lossy.len() {
            lossless
        } else {
            lossy
        }
    } else {
        lossy
    };
    Ok(stored(ImageKind::WebP, width, height, best))
}

/// The picture shrunk (never enlarged) to fit 4K either way round.
fn fit_4k(picture: image::DynamicImage) -> image::DynamicImage {
    let (width, height) = (picture.width(), picture.height());
    let (max_width, max_height) = if width >= height {
        (LONG_SIDE, SHORT_SIDE)
    } else {
        (SHORT_SIDE, LONG_SIDE)
    };
    if width <= max_width && height <= max_height {
        return picture;
    }
    picture.resize(max_width, max_height, image::imageops::FilterType::Lanczos3)
}

/// True for pictures with few colors (logos, drawings, screenshots).
fn is_graphic(rgba: &image::RgbaImage) -> bool {
    let mut colors = std::collections::HashSet::new();
    for pixel in rgba.pixels() {
        colors.insert(pixel.0);
        if colors.len() > GRAPHIC_COLORS {
            return false;
        }
    }
    true
}

fn encode_webp(
    rgba: &image::RgbaImage,
    opaque: bool,
    lossless: bool,
) -> Result<Vec<u8>, MediaError> {
    let (width, height) = rgba.dimensions();
    // Without see-through parts, no alpha channel is stored.
    let rgb;
    let encoder = if opaque {
        rgb = image::DynamicImage::ImageRgba8(rgba.clone()).to_rgb8();
        webp::Encoder::from_rgb(rgb.as_raw(), width, height)
    } else {
        webp::Encoder::from_rgba(rgba.as_raw(), width, height)
    };
    let encoded = if lossless {
        encoder.encode_simple(true, 100.0)
    } else {
        encoder.encode_simple(false, WEBP_QUALITY)
    }
    .map_err(|error| MediaError::Convert(format!("{error:?}")))?;
    Ok(encoded.to_vec())
}

#[cfg(test)]
#[path = "../../tests/unit/pictures/import.rs"]
mod tests;
