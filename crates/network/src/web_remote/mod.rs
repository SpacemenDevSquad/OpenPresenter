//! The web remote's files (ADR-0023): which version is in the web-files
//! folder, finding releases on GitHub, and downloading, unpacking and
//! deleting them. Blocking: run off the window thread.

mod installing;
mod releases;

pub use installing::{delete, install, installed_browsers, installed_version};
pub use releases::{Release, latest_release};

/// How far installing a release is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// Downloading the zip: how much has arrived, 0 to 1.
    Downloading(f32),
    /// Unpacking it: how many of its files are written, 0 to 1.
    Unpacking(f32),
}

/// Why the web remote couldn't be found, downloaded or unpacked.
#[derive(Debug, thiserror::Error)]
pub enum WebRemoteError {
    /// GitHub couldn't be reached, or answered with an error.
    #[error("couldn't reach GitHub: {0}")]
    Network(String),
    /// No release has the web remote's zip.
    #[error("no release of the Web Remote was found")]
    NoRelease,
    /// The download isn't a web remote.
    #[error("the download isn't a Web Remote: {0}")]
    Damaged(String),
    /// The files couldn't be written or deleted.
    #[error("{0}")]
    Files(#[from] std::io::Error),
}
