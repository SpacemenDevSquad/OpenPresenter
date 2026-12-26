//! # Media
//!
//! Turns a picture someone adds into what OpenPresenter stores (ADR-0009):
//!
//! - **Animated GIFs** stay GIFs (the output plays them, ADR-0009), rewritten with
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
//! - Pictures and videos are added by the operator. The output engine uses
//!   only [`gstreamer_setup`] and [`screen_source`].
//! - **Videos** (ADR-0011, [`add_video`], [`convert_video`]): read with GStreamer (on a
//!   background thread), named by a fingerprint and copied into the media
//!   folder.
//! - **Playback preview** (ADR-0011, [`VideoPreview`]): plays a video with
//!   its sound in the operator's Playback window, so the user can choose
//!   where it starts and stops; and **posters** ([`video_poster`],
//!   ADR-0011): a picture from each video for the editor.
//! - **Sound devices** ([`audio_devices`], ADR-0012): the list Settings →
//!   Audio picks from; the preview plays through the chosen monitoring
//!   device.
//! - **Cameras and sound inputs** ([`video_inputs`], [`sound_inputs`],
//!   ADR-0013): the lists a Live Input picks from; and the editor's small
//!   preview of the one chosen ([`LivePreview`], ADR-0013), which opens it
//!   while it is selected.

mod audio;
mod error;
pub mod gstreamer_setup;
mod live_input;
mod pictures;
mod video;

pub use crate::audio::devices::{AudioDevice, audio_devices};
pub use crate::live_input::devices::{sound_inputs, video_inputs};
pub use crate::live_input::error::LiveInputError;
pub use crate::live_input::preview::{LivePreview, LivePreviewEvent, PreviewSource};
pub use crate::live_input::screen_source::screen_source;
pub use crate::pictures::import::{EXTENSIONS, import, import_file, import_rgba};
pub use crate::video::add::{AUDIO_EXTENSIONS, VIDEO_EXTENSIONS, add_audio, add_video};
pub use crate::video::convert::convert_video;
pub use crate::video::max_resolution::MaxResolution;
pub use crate::video::media_folder::{CONVERTING_FOLDER, remove_waiting_copy, tidy_media_folder};
pub use crate::video::preview::poster::video_poster;
pub use crate::video::preview::{PreviewEvent, PreviewFrame, VideoPreview};
pub use error::MediaError;

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
