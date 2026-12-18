//! What can go wrong.

use crate::schema::SCHEMA_VERSION;
use std::path::PathBuf;

/// Problems with the database.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The OS settings folder couldn't be determined (for example `HOME`
    /// isn't set).
    #[error("could not find the settings folder (is HOME set?)")]
    NoSettingsFolder,
    /// The settings folder couldn't be created.
    #[error("could not create {}: {source}", path.display())]
    Folder {
        /// The folder.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// A file couldn't be read, copied, moved or deleted.
    #[error("{}: {source}", path.display())]
    File {
        /// The file or folder.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// There is no OpenPresenter library in this file.
    #[error("{} isn't an OpenPresenter library", .0.display())]
    NotALibrary(PathBuf),
    /// The user canceled it.
    #[error("canceled")]
    Canceled,
    /// SQLite reported an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The database was made by a newer OpenPresenter.
    #[error(
        "the database was made by a newer OpenPresenter (schema version {0}); this version \
         understands version {SCHEMA_VERSION}. Please update OpenPresenter"
    )]
    NewerSchema(u32),
    /// The file isn't a 1.0 database: damaged, or from a pre-release
    /// version.
    #[error("the database is damaged, or from a pre-release version of OpenPresenter")]
    Damaged,
    /// A backup can't be restored: it is damaged (or not a whole
    /// database).
    #[error("This backup is damaged, so it can't be restored.")]
    DamagedBackup,
    /// A backup can't be restored: an earlier build made its tables
    /// differently (before 1.0, version 1 still changes in place).
    #[error("This backup is from an earlier build of OpenPresenter, so it can't be restored.")]
    EarlierBackup,
    /// A stored deck's slides couldn't be read.
    #[error("a deck's slides are damaged: {0}")]
    Slides(#[from] serde_json::Error),
    /// A category name or deck title was empty.
    #[error("the name can't be empty")]
    EmptyName,
    /// Another deck already has this title.
    #[error("there is already a deck called “{0}” in the library")]
    TitleTaken(String),
}
