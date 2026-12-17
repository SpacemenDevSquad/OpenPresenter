//! Adding a video (ADR-0011): every video is stored as **H.264 MP4**
//! (sound as AAC), without metadata, at most 4K, named by a fingerprint of
//! the stored file and kept once in the media folder.
//!
//! - A video that already is H.264 (sound AAC or none) and fits 4K is only
//!   **rewritten** into MP4: fast, and no quality is lost.
//! - Anything else is **converted** with the computer's own encoder
//!   (VideoToolbox, Media Foundation, VA-API…); nothing like x264 is
//!   bundled. A computer without one is told to convert the video first,
//!   for example with HandBrake.
//!
//! Both go through GStreamer, on the caller's (background) thread, and
//! report their progress.

pub(crate) mod add;
pub(crate) mod convert;
pub(crate) mod encoders;
pub(crate) mod max_resolution;
pub(crate) mod media_folder;
pub(crate) mod pipelines;
pub(crate) mod preview;
pub(crate) mod probe;

#[cfg(test)]
#[path = "../../tests/unit/video/support.rs"]
mod test_support;

#[cfg(test)]
#[path = "../../tests/unit/video.rs"]
mod tests;
