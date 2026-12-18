//! What can go wrong.

use std::path::PathBuf;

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
    /// HEIC/HEIF pictures can't be read: the HEVC decoder is missing.
    #[error(
        "HEIC pictures (from iPhones) can't be read: the HEVC decoder is missing. \
         Please reinstall OpenPresenter, or export the picture as JPEG or PNG"
    )]
    HeicUnsupported,
    /// The picture couldn't be converted.
    #[error("the picture couldn't be converted: {0}")]
    Convert(String),
    /// The file isn't a video OpenPresenter can read (ADR-0011).
    #[error("this isn't a video OpenPresenter can read ({0})")]
    NotAVideo(String),
    /// The file isn't a sound OpenPresenter can read (ADR-0012).
    #[error("this isn't a sound file OpenPresenter can read ({0})")]
    NotAudio(String),
}
