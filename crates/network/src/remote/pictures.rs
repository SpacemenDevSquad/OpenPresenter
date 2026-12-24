//! Props' pictures for Controllers: small JPEGs, in base64 to go inside
//! the sealed JSON messages.

use image::ExtendedColorType;
use image::codecs::jpeg::JpegEncoder;

/// Good enough for a small button, at a few kilobytes.
const QUALITY: u8 = 75;

/// A picture `width` × `height` with premultiplied `rgba` pixels, laid
/// over black as OpenPresenter's quick menu shows props, as a JPEG in
/// base64. `None` if the pixels don't match the size.
pub(crate) fn jpeg_base64(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let expected = usize::try_from(u64::from(width) * u64::from(height) * 4).ok()?;
    if rgba.len() != expected || width == 0 || height == 0 {
        return None;
    }
    // Premultiplied colors are already the colors over black.
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY)
        .encode(&rgb, width, height, ExtendedColorType::Rgb8)
        .ok()?;
    Some(base64(&jpeg))
}

/// `bytes` in standard base64, with padding, as browsers' `atob` and data
/// URLs read it.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let joined = chunk
            .iter()
            .enumerate()
            .fold(0u32, |joined, (place, byte)| {
                joined | u32::from(*byte) << (16 - 8 * place)
            });
        for place in 0..4 {
            if place <= chunk.len() {
                let letter = (joined >> (18 - 6 * place)) & 63;
                text.push(char::from(LETTERS[letter as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[cfg(test)]
#[path = "../../tests/unit/remote/pictures.rs"]
mod tests;
