//! HEIC/HEIF pictures (iPhone photos).
//!
//! The file is read here ([`container`]), and its tiles are decoded by the
//! HEVC decoder OpenPresenter already carries for videos ([`decoding`]):
//! no codec is added for pictures (ADR-0009). It is about ten times faster
//! than macOS's own `sips`, which stays as the fallback there for pictures
//! this reader refuses.

mod boxes;
mod container;
mod decoding;
#[cfg(target_os = "macos")]
mod macos;
mod pixels;

use crate::MediaError;

/// True for HEIC/HEIF files: an ISO media file whose brand is one of the
/// HEIF ones.
pub(crate) fn is_heic(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
        )
}

/// The picture, upright.
pub(crate) fn read(bytes: &[u8]) -> Result<image::DynamicImage, MediaError> {
    let picture = read_here(bytes).map(image::DynamicImage::ImageRgba8);
    #[cfg(target_os = "macos")]
    if let Err(error) = &picture {
        tracing::info!(%error, "couldn't read the HEIC picture; trying macOS's reader");
        return macos::read(bytes);
    }
    picture
}

/// The picture, with OpenPresenter's own reader.
fn read_here(bytes: &[u8]) -> Result<image::RgbaImage, MediaError> {
    decoding::decode(&container::layout(bytes)?)
}

#[cfg(test)]
#[path = "../../../tests/unit/pictures/heic/mod.rs"]
mod tests;
