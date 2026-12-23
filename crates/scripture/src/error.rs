//! What can go wrong, in words the user can read.

use std::path::PathBuf;

/// Why listing, downloading or reading a translation failed.
#[derive(Debug, thiserror::Error)]
pub enum ScriptureError {
    /// bible.helloao.org couldn't be reached, or refused.
    #[error("couldn't reach bible.helloao.org: {0}")]
    Network(String),
    /// YouVersion couldn't be reached, or failed.
    #[error("couldn't reach YouVersion: {0}")]
    YouVersion(String),
    /// YouVersion refused the API key, or there is none.
    #[error("the YouVersion API key isn't valid")]
    BadKey,
    /// What came back, or a file on disk, isn't what was expected.
    #[error("the translation is damaged: {0}")]
    Damaged(String),
    /// A translation's name that can't be a folder name.
    #[error("\"{0}\" isn't a translation this can download")]
    BadId(String),
    /// A file couldn't be read or written.
    #[error("couldn't use {path}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
}

/// An I/O error about `path`.
pub(crate) fn io(path: &std::path::Path) -> impl FnOnce(std::io::Error) -> ScriptureError + '_ {
    move |source| ScriptureError::Io {
        path: path.to_path_buf(),
        source,
    }
}
