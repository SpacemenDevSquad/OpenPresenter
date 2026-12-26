//! Removing OpenPresenter (ADR-0017). [`find`] finds the installed copy
//! while OpenPresenter runs; [`Uninstaller::remove_after_exit`], as it
//! quits, starts a small helper that waits for both programs to end,
//! deletes the files it is given, then removes the app: the `.app` on
//! macOS and the AppImage on Linux are deleted; on Windows the installer's
//! own uninstaller runs, as Settings → Apps would.

use crate::UpdateError;
#[cfg(all(unix, not(target_os = "macos")))]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
#[cfg(windows)]
use windows as platform;

/// The installed copy of OpenPresenter, ready to be removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uninstaller {
    /// The `.app` (macOS) or AppImage (Linux) to delete, or the installer's
    /// uninstaller to run (Windows).
    installed: PathBuf,
}

/// The installed copy this program runs from. [`UpdateError::NotInstalled`]
/// for a development build; an error too if its folder can't be changed.
pub fn find() -> Result<Uninstaller, UpdateError> {
    platform::find().map(|installed| Uninstaller { installed })
}

impl Uninstaller {
    /// Starts the helper that, once OpenPresenter has ended, deletes
    /// `remove` (folders with everything in them), then each of
    /// `remove_if_empty` that has nothing left in it, then the app. Call it
    /// just before quitting.
    pub fn remove_after_exit(
        &self,
        remove: &[PathBuf],
        remove_if_empty: &[PathBuf],
    ) -> Result<(), UpdateError> {
        platform::remove_after_exit(&self.installed, remove, remove_if_empty)
    }
}

/// The output engine's program, which may still be closing.
#[cfg(unix)]
const OUTPUT_ENGINE: &str = "openpresenter-output";

/// Whether files can be made in `folder`, so the app in it can be deleted.
#[cfg(unix)]
fn can_change(folder: &Path) -> Result<(), UpdateError> {
    let probe = folder.join(format!(".openpresenter-uninstall-{}", std::process::id()));
    std::fs::write(&probe, b"")
        .and_then(|()| std::fs::remove_file(&probe))
        .map_err(|_| {
            UpdateError::Install(format!(
                "OpenPresenter is in a folder you can't change ({})",
                folder.display()
            ))
        })
}

/// The shell helper for macOS and Linux: waits for OpenPresenter (`$1`)
/// and its output engine (`$3`, the program's name) to end, deletes the
/// first `$4` of the paths after it, removes each of the rest if it is
/// empty, and deletes the app (`$2`).
#[cfg(unix)]
const REMOVE_SCRIPT: &str = r#"
pid=$1; app=$2; engine=$3; count=$4; shift 4
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
waited=0
while pgrep -u "$(id -u)" -f "$engine" >/dev/null 2>&1 && [ "$waited" -lt 50 ]; do
    sleep 0.2; waited=$((waited + 1))
done
sleep 1
for path in "$@"; do
    if [ "$count" -gt 0 ]; then
        rm -rf -- "$path"; count=$((count - 1))
    else
        rmdir -- "$path" 2>/dev/null
    fi
done
rm -rf -- "$app"
"#;

/// Starts `REMOVE_SCRIPT` on its own, so it outlives OpenPresenter.
#[cfg(unix)]
fn start_removal(
    installed: &Path,
    remove: &[PathBuf],
    remove_if_empty: &[PathBuf],
) -> Result<(), UpdateError> {
    use std::os::unix::process::CommandExt;
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(REMOVE_SCRIPT)
        .arg("openpresenter-uninstall")
        .arg(std::process::id().to_string())
        .arg(installed)
        .arg(OUTPUT_ENGINE)
        .arg(remove.len().to_string())
        .args(remove)
        .args(remove_if_empty)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(crate::install::failed("couldn't start uninstalling"))
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

#[cfg(windows)]
mod windows;

#[cfg(all(test, unix))]
#[path = "../tests/unit/uninstall.rs"]
mod tests;
