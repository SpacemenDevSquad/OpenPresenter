//! What is known about an update.

use ::updates::install::Prepared;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use updates::Download;

/// What the update pop-up shows (`update-dialog-mode`).
pub(crate) const DIALOG_FOUND: i32 = 0;

pub(crate) const DIALOG_DOWNLOADING: i32 = 1;

pub(crate) const DIALOG_UPDATED: i32 = 2;

pub(crate) const DIALOG_FAILED: i32 = 3;

pub(crate) const DIALOG_INSTALLING: i32 = 4;

/// The update pop-up's buttons (`update-dialog-answer`); anything else
/// closes it (Ignore, OK).
pub(crate) const ANSWER_UPDATE_NOW: i32 = 0;

pub(crate) const ANSWER_NOTES: i32 = 1;

pub(crate) const ANSWER_CANCEL: i32 = 3;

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
    /// Set by Cancel: stops the running download, whose result is then
    /// ignored. Each download has its own.
    pub(crate) canceled: Arc<AtomicBool>,
    /// An update unpacked and ready, installed when OpenPresenter quits.
    pub(crate) ready: Option<(String, Prepared)>,
    /// Start the new version once it is installed (Update Now).
    pub(crate) restart: bool,
    /// The release notes page the pop-up's Release Notes opens.
    pub(crate) dialog_notes: String,
}

impl UpdateState {
    /// Whether the update found, or waiting to be installed, is a
    /// pre-release.
    pub(crate) fn holds_pre_release(&self) -> bool {
        let found = self.found.as_ref().map(|found| &found.version);
        let ready = self.ready.as_ref().map(|(version, _)| version);
        found
            .into_iter()
            .chain(ready)
            .any(|version| updates::is_pre_release(version))
    }

    /// Forgets the update found: it is neither offered nor installed.
    pub(crate) fn forget_found(&mut self) {
        self.found = None;
        self.ready = None;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/settings/updates.rs"]
mod tests;
