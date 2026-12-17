//! What can go wrong.

use std::path::PathBuf;

/// What can go wrong when importing.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file couldn't be read.
    #[error("couldn't read {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The file isn't a ProPresenter 7 song.
    #[error("“{0}” isn't a ProPresenter 7 song")]
    NotASong(String),
    /// The file isn't a ProPresenter 7 playlist.
    #[error("“{0}” isn't a ProPresenter 7 playlist")]
    NotAPlaylist(String),
}
