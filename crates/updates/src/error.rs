//! What can go wrong.

/// Why a check or a download couldn't be trusted or finished.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// This build has no public key to check signatures with.
    #[error("updates aren't set up in this build")]
    NotSetUp,
    /// openpresenter.org couldn't be reached, or answered with an error.
    #[error("couldn't reach openpresenter.org: {0}")]
    Network(String),
    /// The signature doesn't match: the file was changed, or isn't the
    /// developer's.
    #[error("the update isn't signed by OpenPresenter's developer")]
    BadSignature,
    /// The file couldn't be understood.
    #[error("the update information is damaged: {0}")]
    Damaged(String),
    /// This copy of OpenPresenter wasn't installed from an installer (a
    /// developer build), so there is nothing to replace.
    #[error("only an installed OpenPresenter can update itself")]
    NotInstalled,
    /// The download was stopped on purpose.
    #[error("the download was canceled")]
    Canceled,
    /// Unpacking or installing the update failed.
    #[error("{0}")]
    Install(String),
}
