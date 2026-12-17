//! SVG drawings, rewritten in a plain form.

use crate::error::MediaError;
use crate::pictures::import::stored;
use model::{ImageKind, StoredImage};

/// True for SVG text (optionally after a byte-order mark, an XML header or
/// comments).
pub(crate) fn is_svg(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(start);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    (text.starts_with('<')) && text.contains("<svg")
}

/// An SVG rewritten in a plain form: no metadata, comments or editor data;
/// text turned into shapes (with this computer's fonts).
pub(crate) fn svg(bytes: &[u8]) -> Result<StoredImage, MediaError> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(bytes, &options)
        .map_err(|error| MediaError::NotAPicture(error.to_string()))?;
    let size = tree.size();
    let text = tree.to_string(&usvg::WriteOptions::default());
    Ok(stored(
        ImageKind::Svg,
        size.width().ceil().max(1.0) as u32,
        size.height().ceil().max(1.0) as u32,
        text.into_bytes(),
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/pictures/svg.rs"]
mod tests;
