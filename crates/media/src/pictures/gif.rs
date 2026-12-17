//! Animated GIFs, kept moving.

use crate::error::MediaError;
use crate::pictures::import::stored;
use model::{ImageKind, StoredImage};
use std::io::Cursor;

/// How many frames a GIF has (0 if it can't be read).
pub(crate) fn gif_frames(bytes: &[u8]) -> usize {
    let Ok(mut decoder) = gif::DecodeOptions::new().read_info(Cursor::new(bytes)) else {
        return 0;
    };
    let mut frames = 0;
    while let Ok(Some(_)) = decoder.next_frame_info() {
        frames += 1;
        if frames > 1 {
            break;
        }
    }
    frames
}

/// An animated GIF rewritten with only what plays it: the frames, their
/// timing and placement, the palettes and the repeat count. Comments and
/// other extensions (metadata) are left out.
pub(crate) fn animated_gif(bytes: &[u8]) -> Result<StoredImage, MediaError> {
    let convert = |error: &dyn std::fmt::Display| MediaError::Convert(error.to_string());
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    let mut decoder = options
        .read_info(Cursor::new(bytes))
        .map_err(|error| MediaError::NotAPicture(error.to_string()))?;
    let (width, height) = (decoder.width(), decoder.height());
    let palette = decoder
        .global_palette()
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    let repeat = decoder.repeat();
    let mut output = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut output, width, height, &palette)
            .map_err(|error| convert(&error))?;
        encoder
            .set_repeat(repeat)
            .map_err(|error| convert(&error))?;
        while let Some(frame) = decoder.read_next_frame().map_err(|error| convert(&error))? {
            encoder
                .write_frame(frame)
                .map_err(|error| convert(&error))?;
        }
    }
    Ok(stored(
        ImageKind::Gif,
        u32::from(width),
        u32::from(height),
        output,
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/pictures/gif.rs"]
mod tests;
