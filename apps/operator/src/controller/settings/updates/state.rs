//! What is known about an update.

use ::updates::install::Prepared;
use updates::Download;

/// What the update pop-up shows (`update-dialog-mode`).
pub(crate) const DIALOG_FOUND: i32 = 0;

pub(crate) const DIALOG_WORKING: i32 = 1;

pub(crate) const DIALOG_UPDATED: i32 = 2;

pub(crate) const DIALOG_FAILED: i32 = 3;

/// The update pop-up's buttons (`update-dialog-answer`); anything else
/// closes it (Ignore, OK).
pub(crate) const ANSWER_UPDATE_NOW: i32 = 0;

pub(crate) const ANSWER_NOTES: i32 = 1;

/// An update a check found.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub(crate) version: String,
    pub(crate) notes: String,
    pub(crate) download: Option<Download>,
}

/// This session's updates.
#[derive(Debug, Default)]
pub(crate) struct UpdateState {
    /// What the last check found.
    pub(crate) found: Option<Found>,
    /// A version the user chose Ignore for: no more pop-ups for it, except
    /// after Check Now.
    pub(crate) ignored: Option<String>,
    /// Downloading and unpacking (one at a time).
    pub(crate) busy: bool,
    /// An update unpacked and ready, installed when OpenPresenter quits.
    pub(crate) ready: Option<(String, Prepared)>,
    /// Start the new version once it is installed (Update Now).
    pub(crate) restart: bool,
    /// The release notes page the pop-up's Release Notes opens.
    pub(crate) dialog_notes: String,
}
