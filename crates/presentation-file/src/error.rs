//! What can go wrong.

use crate::container::format::FORMAT_VERSION;
use std::path::PathBuf;

/// Problems reading, writing or importing files.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    /// The file couldn't be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The file doesn't start like an `.opp` file.
    #[error("this is not an OpenPresenter presentation (.opp) file")]
    NotAPresentation,
    /// The file doesn't start like an `.oplib` file.
    #[error("this is not an OpenPresenter library (.oplib) file")]
    NotALibrary,
    /// The file doesn't start like an `.opb` bundle.
    #[error("this is not an OpenPresenter playlist bundle (.opb) file")]
    NotABundle,
    /// The file doesn't start like an `.opd` file.
    #[error("this is not an OpenPresenter deck (.opd) file")]
    NotADeck,
    /// The file doesn't start like an `.opm` file.
    #[error("this is not an OpenPresenter macro (.opm) file")]
    NotAMacro,
    /// The file was saved by a newer OpenPresenter.
    #[error(
        "this file was saved by a newer OpenPresenter (file format {found}); \
         this version reads format {FORMAT_VERSION}. Please update OpenPresenter"
    )]
    NewerVersion {
        /// The file's format version.
        found: u16,
    },
    /// The file was saved by a pre-release whose files aren't read.
    #[error(
        "this file was saved by an older pre-release of OpenPresenter \
         (file format {found}), which this version can't open"
    )]
    OlderVersion {
        /// The file's format version.
        found: u16,
    },
    /// The file is damaged or incomplete.
    #[error("the file is damaged: {0}")]
    Damaged(String),
    /// The data couldn't be encoded.
    #[error("could not encode the file: {0}")]
    Encode(String),
}
