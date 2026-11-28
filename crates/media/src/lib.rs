//! # Media
//!
//! Turns a picture someone adds into what OpenPresenter stores (ADR-0023):
//!
//! - **Animated GIFs** stay GIFs (the output plays them, ADR-0054), rewritten with
//!   only their frames and timing.
//! - **SVG drawings** stay SVGs, rewritten in a plain form: no metadata,
//!   comments or editor data, and text turned into shapes so it looks the
//!   same on every computer.
//! - **Everything else** (PNG, JPEG, single-frame GIF, BMP, TIFF, WebP,
//!   ICO, and HEIC where the computer can read it) becomes **WebP**: turned
//!   the way the camera meant (EXIF orientation), shrunk to fit 4K
//!   (3840 × 2160, either way round), and encoded lossy at quality 85, or
//!   lossless when that is smaller (flat graphics, logos). The new file
//!   carries no metadata (camera, location, editor).
//!
//! ## Boundaries
//!
//! - Reads files and bytes; produces [`model::StoredImage`]. No UI, no
//!   database.
//! - Used by the operator only (the output engine only draws stored
//!   pictures, in `slide-render`).
//! - **Videos** (ADR-0037, ADR-0039, [`add_video`], [`convert_video`]): read with GStreamer (on a
//!   background thread), named by a fingerprint and copied into the media
//!   folder. This crate is the one place outside the output engine that
//!   uses GStreamer (CLAUDE.md, Rule 3).
//! - **Playback preview** (ADR-0042, [`VideoPreview`]): plays a video with
//!   its sound in the operator's Playback window, so the user can choose
//!   where it starts and stops; and **posters** ([`video_poster`],
//!   ADR-0044): a picture from each video for the editor.
//! - **Sound devices** ([`audio_devices`], ADR-0046): the list Settings →
//!   Audio picks from; the preview plays through the chosen monitoring
//!   device.
//! - **Cameras and sound inputs** ([`video_inputs`], [`sound_inputs`],
//!   ADR-0073): the lists a Live Input picks from; and the editor's small
//!   preview of the one chosen ([`LivePreview`], ADR-0079), which opens it
//!   while it is selected.

mod audio;
mod gstreamer_setup;
mod heic;
mod inputs;
mod live_preview;
mod preview;
mod video;

pub use audio::{AudioDevice, audio_devices};
pub use inputs::{sound_inputs, video_inputs};
pub use live_preview::{LivePreview, LivePreviewEvent, PreviewSource};
pub use preview::{PreviewEvent, PreviewFrame, VideoPreview, video_poster};

pub use video::{
    AUDIO_EXTENSIONS, CONVERTING_FOLDER, MaxResolution, VIDEO_EXTENSIONS, add_audio, add_video,
    convert_video, remove_waiting_copy, tidy_media_folder,
};

use model::{ImageId, ImageKind, StoredImage};
use std::io::Cursor;
use std::path::{Path, PathBuf};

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

/// What can go wrong when adding a picture.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    /// The file couldn't be read.
    #[error("couldn't read {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The file isn't a picture OpenPresenter can read.
    #[error("this isn't a picture OpenPresenter can read ({0})")]
    NotAPicture(String),
    /// HEIC/HEIF pictures can't be read on this computer.
    #[error(
        "HEIC pictures (from iPhones) can't be read on this computer yet. \
         Please export it as JPEG or PNG first"
    )]
    HeicUnsupported,
    /// The picture couldn't be converted.
    #[error("the picture couldn't be converted: {0}")]
    Convert(String),
    /// The file isn't a video OpenPresenter can read (ADR-0037).
    #[error("this isn't a video OpenPresenter can read ({0})")]
    NotAVideo(String),
    /// The file isn't a sound OpenPresenter can read (ADR-0055).
    #[error("this isn't a sound file OpenPresenter can read ({0})")]
    NotAudio(String),
}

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
        return still(&heic::to_png(bytes)?);
    }
    still(bytes)
}

/// A stored picture from its final bytes.
fn stored(kind: ImageKind, width: u32, height: u32, bytes: Vec<u8>) -> StoredImage {
    StoredImage {
        id: ImageId::of(&bytes),
        kind,
        width,
        height,
        bytes,
    }
}

// ---------------------------------------------------------------------------
// Still pictures → WebP
// ---------------------------------------------------------------------------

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
/// bytes), such as a drawn PowerPoint slide (ADR-0030): shrunk to fit 4K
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

// ---------------------------------------------------------------------------
// Animated GIFs
// ---------------------------------------------------------------------------

/// How many frames a GIF has (0 if it can't be read).
fn gif_frames(bytes: &[u8]) -> usize {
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
fn animated_gif(bytes: &[u8]) -> Result<StoredImage, MediaError> {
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

// ---------------------------------------------------------------------------
// SVG drawings
// ---------------------------------------------------------------------------

/// True for SVG text (optionally after a byte-order mark, an XML header or
/// comments).
fn is_svg(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(start);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    (text.starts_with('<')) && text.contains("<svg")
}

/// An SVG rewritten in a plain form: no metadata, comments or editor data;
/// text turned into shapes (with this computer's fonts).
fn svg(bytes: &[u8]) -> Result<StoredImage, MediaError> {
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
mod tests;
