//! # Updates
//!
//! Finds out whether a newer OpenPresenter is out (ADR-0018). Only when the
//! user has turned update checks on (or clicks Check Now): OpenPresenter
//! makes no network calls otherwise.
//!
//! A check fetches two small files from openpresenter.org, nothing else is
//! sent:
//!
//! - `latest.json` ([`Manifest`]): the newest version, a link to its notes,
//!   and for each system ([`platform`]) its download: address, size and
//!   minisign signature.
//! - `latest.json.minisig`: the developer's minisign signature of exactly
//!   those bytes.
//!
//! Pre-releases have files of their own (`pre-release/latest.json`), asked
//! for only when the user wants pre-releases. Without that, a pre-release is
//! refused whatever the website answers.
//!
//! The signature is checked against the public key built into the app
//! (`update-key.pub` in this crate) before anything in the file is
//! believed, so a changed file, or one from anyone else, is refused even if
//! the website is taken over. A download is checked the same way, with its
//! own signature from the manifest ([`verify_download`]).
//!
//! Installing an update ([`download`], then [`install`]) downloads this
//! system's installer, checks its signature as it arrives, unpacks it next
//! to the installed app, and hands over to a small helper that replaces
//! the app once OpenPresenter has quit (ADR-0018). [`uninstall`] removes
//! it the same way, with its files if the user wants (ADR-0017).
//!
//! ## Boundaries
//!
//! - Blocking calls: run them off the UI thread. Never at startup, never on
//!   the output engine's side.
//! - No UI.

mod checking;
mod downloading;
mod error;
mod source;
mod version;

pub use checking::{Check, Download, Manifest, check, platform};
pub use downloading::{download, download_folder, verify_download};
pub use error::UpdateError;
pub use version::{is_newer, is_pre_release};

pub mod install;
pub mod uninstall;

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
