//! Installing a downloaded update (ADR-0018), in two steps:
//!
//! 1. [`prepare`], while OpenPresenter runs: unpacks the downloaded
//!    installer into a ready copy beside the installed app (macOS: the new
//!    `.app` from the `.dmg`, checked with `codesign`; Linux: the new
//!    AppImage). On Windows the installer itself is the ready copy.
//! 2. [`install_after_exit`], as OpenPresenter quits: starts a small helper
//!    that waits for this process to end, then swaps the ready copy in (or
//!    runs the Windows installer quietly), and, if asked, starts the new
//!    version.
//!
//! The download's signature was checked by [`crate::download`] before any
//! of this; nothing here runs a file that wasn't signed by the developer.

use crate::UpdateError;
#[cfg(all(unix, not(target_os = "macos")))]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use windows as platform;

/// An update ready to be installed when OpenPresenter quits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// What replaces the app (macOS, Linux), or the installer to run
    /// (Windows).
    pub new: PathBuf,
    /// The installed app it replaces: the `.app` (macOS), the AppImage
    /// (Linux), or `openpresenter.exe` (Windows).
    pub installed: PathBuf,
}

/// Unpacks `downloaded` (this system's installer, already checked) next to
/// the installed app. Blocking: a few seconds.
pub fn prepare(downloaded: &Path) -> Result<Prepared, UpdateError> {
    platform::prepare(downloaded)
}

/// Starts the helper that installs `prepared` once this process has ended,
/// then starts the new version if `restart`. Call it just before quitting.
pub fn install_after_exit(prepared: &Prepared, restart: bool) -> Result<(), UpdateError> {
    platform::install_after_exit(prepared, restart)
}

pub(crate) fn failed(what: &str) -> impl Fn(std::io::Error) -> UpdateError + '_ {
    move |error| UpdateError::Install(format!("{what}: {error}"))
}

/// The shell helper for macOS and Linux: waits for OpenPresenter (`$1`) to
/// end, moves the installed app (`$2`) aside, moves the new one (`$3`) into
/// its place (putting the old one back if that fails), deletes the old one,
/// and starts the new one with `$4` if it is not empty.
#[cfg(unix)]
const SWAP_SCRIPT: &str = r#"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
sleep 1
aside="$2.replaced-$$"
if mv "$2" "$aside"; then
    if mv "$3" "$2"; then
        rm -rf "$aside"
    else
        mv "$aside" "$2"
        exit 1
    fi
fi
if [ -n "$4" ]; then
    eval "$4"
fi
"#;

/// Starts `SWAP_SCRIPT` on its own, so it outlives OpenPresenter.
#[cfg(unix)]
fn start_swap(prepared: &Prepared, start_command: &str) -> Result<(), UpdateError> {
    use std::os::unix::process::CommandExt;
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(SWAP_SCRIPT)
        .arg("openpresenter-update")
        .arg(std::process::id().to_string())
        .arg(&prepared.installed)
        .arg(&prepared.new)
        .arg(start_command)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(failed("couldn't start the installer"))
}

/// Quotes `text` for the shell.
#[cfg(unix)]
pub(crate) fn quoted(text: &Path) -> String {
    format!("'{}'", text.to_string_lossy().replace('\'', r"'\''"))
}

#[cfg(target_os = "macos")]
pub(crate) mod macos;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

#[cfg(windows)]
pub(crate) mod windows;

#[cfg(all(test, unix))]
#[path = "../tests/unit/install.rs"]
mod tests;
