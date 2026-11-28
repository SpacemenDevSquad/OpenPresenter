//! Installing a downloaded update (ADR-0094), in two steps:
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
use std::path::{Path, PathBuf};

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

fn failed(what: &str) -> impl Fn(std::io::Error) -> UpdateError + '_ {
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
fn quoted(text: &Path) -> String {
    format!("'{}'", text.to_string_lossy().replace('\'', r"'\''"))
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Prepared, failed, quoted, start_swap};
    use crate::UpdateError;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// The `.app` this program runs from.
    fn installed_app() -> Result<PathBuf, UpdateError> {
        let program = std::env::current_exe().map_err(failed("couldn't find OpenPresenter"))?;
        program
            .ancestors()
            .find(|folder| folder.extension().is_some_and(|ending| ending == "app"))
            .map(Path::to_path_buf)
            .ok_or(UpdateError::NotInstalled)
    }

    /// The developer team that signed an app, if any (`codesign -dv`).
    fn team(app: &Path) -> Option<String> {
        let output = Command::new("codesign").arg("-dv").arg(app).output().ok()?;
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("TeamIdentifier="))
            .map(str::trim)
            .filter(|team| *team != "not set")
            .map(str::to_string)
    }

    pub(super) fn prepare(downloaded: &Path) -> Result<Prepared, UpdateError> {
        prepare_for(downloaded, installed_app()?)
    }

    /// [`prepare`] for the app at `installed`.
    pub(super) fn prepare_for(
        downloaded: &Path,
        installed: PathBuf,
    ) -> Result<Prepared, UpdateError> {
        let folder = installed.parent().ok_or(UpdateError::NotInstalled)?;
        let ready = folder.join(".OpenPresenter-update.app");
        if ready.exists() {
            std::fs::remove_dir_all(&ready).map_err(failed("couldn't clear an old update"))?;
        }

        // Open the disk image where nothing shows it, copy the app out,
        // close it again.
        let mount = downloaded.with_extension("mount");
        let _ = std::fs::create_dir_all(&mount);
        let attached = Command::new("hdiutil")
            .args([
                "attach",
                "-nobrowse",
                "-readonly",
                "-noautoopen",
                "-noverify",
                "-mountpoint",
            ])
            .arg(&mount)
            .arg(downloaded)
            .output()
            .map_err(failed("couldn't open the update"))?;
        if !attached.status.success() {
            return Err(UpdateError::Install(format!(
                "couldn't open the update: {}",
                String::from_utf8_lossy(&attached.stderr).trim()
            )));
        }
        let copied = (|| {
            let app = std::fs::read_dir(&mount)
                .map_err(failed("couldn't read the update"))?
                .flatten()
                .map(|entry| entry.path())
                .find(|path| path.extension().is_some_and(|ending| ending == "app"))
                .ok_or_else(|| UpdateError::Install("the update has no app in it".into()))?;
            let status = Command::new("ditto")
                .arg(&app)
                .arg(&ready)
                .status()
                .map_err(failed("couldn't copy the update"))?;
            if status.success() {
                Ok(())
            } else {
                Err(UpdateError::Install(format!(
                    "couldn't copy the update into {} (is it writable?)",
                    folder.display()
                )))
            }
        })();
        let _ = Command::new("hdiutil")
            .arg("detach")
            .arg(&mount)
            .arg("-force")
            .output();
        let _ = std::fs::remove_dir(&mount);
        copied?;

        // The new app must be intact and, if this one is, signed by the
        // same developer team.
        let verified = Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&ready)
            .status()
            .map_err(failed("couldn't check the update"))?;
        let same_team = match team(&installed) {
            Some(ours) => team(&ready).as_deref() == Some(ours.as_str()),
            None => true,
        };
        if !verified.success() || !same_team {
            let _ = std::fs::remove_dir_all(&ready);
            return Err(UpdateError::Install(
                "the update isn't signed like this copy of OpenPresenter".into(),
            ));
        }
        Ok(Prepared {
            new: ready,
            installed,
        })
    }

    pub(super) fn install_after_exit(
        prepared: &Prepared,
        restart: bool,
    ) -> Result<(), UpdateError> {
        let start = if restart {
            format!("open {}", quoted(&prepared.installed))
        } else {
            String::new()
        };
        start_swap(prepared, &start)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{Prepared, failed, quoted, start_swap};
    use crate::UpdateError;
    use std::path::{Path, PathBuf};

    pub(super) fn prepare(downloaded: &Path) -> Result<Prepared, UpdateError> {
        // An AppImage knows its own file through APPIMAGE.
        let installed = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|path| path.is_file())
            .ok_or(UpdateError::NotInstalled)?;
        let folder = installed.parent().ok_or(UpdateError::NotInstalled)?;
        let ready = folder.join(".OpenPresenter-update.AppImage");
        std::fs::copy(downloaded, &ready).map_err(failed(&format!(
            "couldn't copy the update into {} (is it writable?)",
            folder.display()
        )))?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ready, std::fs::Permissions::from_mode(0o755))
            .map_err(failed("couldn't make the update runnable"))?;
        Ok(Prepared {
            new: ready,
            installed,
        })
    }

    pub(super) fn install_after_exit(
        prepared: &Prepared,
        restart: bool,
    ) -> Result<(), UpdateError> {
        let start = if restart {
            format!("nohup {} >/dev/null 2>&1 &", quoted(&prepared.installed))
        } else {
            String::new()
        };
        start_swap(prepared, &start)
    }
}

#[cfg(windows)]
mod platform {
    use super::{Prepared, failed};
    use crate::UpdateError;
    use std::path::Path;

    pub(super) fn prepare(downloaded: &Path) -> Result<Prepared, UpdateError> {
        let installed = std::env::current_exe().map_err(failed("couldn't find OpenPresenter"))?;
        // A development build runs from Cargo's target folder, not from an
        // installed copy.
        if installed
            .components()
            .any(|part| part.as_os_str() == "target")
        {
            return Err(UpdateError::NotInstalled);
        }
        Ok(Prepared {
            new: downloaded.to_path_buf(),
            installed,
        })
    }

    /// Quotes `text` for PowerShell.
    fn quoted(text: &Path) -> String {
        format!("'{}'", text.to_string_lossy().replace('\'', "''"))
    }

    pub(super) fn install_after_exit(
        prepared: &Prepared,
        restart: bool,
    ) -> Result<(), UpdateError> {
        use std::os::windows::process::CommandExt;
        // Wait for OpenPresenter to end, run the installer quietly (it asks
        // Windows for permission if it needs it, and installs where the
        // last one did), then start the new version.
        let mut script = format!(
            "Wait-Process -Id {} -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1; \
             Start-Process -Wait -FilePath {} -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'",
            std::process::id(),
            quoted(&prepared.new),
        );
        if restart {
            script.push_str(&format!(
                "; Start-Process -FilePath {}",
                quoted(&prepared.installed)
            ));
        }
        // CREATE_NO_WINDOW | DETACHED_PROCESS: no console, and it outlives
        // OpenPresenter.
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
            ])
            .arg(script)
            .creation_flags(0x0800_0000 | 0x0000_0008)
            .spawn()
            .map(|_| ())
            .map_err(failed("couldn't start the installer"))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// The helper, run for real on files in a test folder: it waits for a
    /// process to end, then swaps the new copy in and runs the start
    /// command.
    #[test]
    fn the_helper_swaps_the_new_copy_in_once_the_process_ends() {
        let folder = std::env::temp_dir().join(format!("op-update-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("Old.app")).expect("made");
        std::fs::create_dir_all(folder.join("New.app")).expect("made");
        std::fs::write(folder.join("Old.app/version"), "old").expect("written");
        std::fs::write(folder.join("New.app/version"), "new").expect("written");
        // Collected on its own thread as soon as it ends, as OpenPresenter's
        // parent (Finder, the Dock, a terminal) does: a process nobody has
        // collected still answers `kill -0`.
        let mut waiting = std::process::Command::new("sleep")
            .arg("1")
            .spawn()
            .expect("sleeps");
        let pid = waiting.id();
        let collector = std::thread::spawn(move || waiting.wait());
        let started = folder.join("started");
        let status = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(SWAP_SCRIPT)
            .arg("test")
            .arg(pid.to_string())
            .arg(folder.join("Old.app"))
            .arg(folder.join("New.app"))
            .arg(format!("touch {}", quoted(&started)))
            .status()
            .expect("runs");
        let _ = collector.join();
        assert!(status.success());
        assert_eq!(
            std::fs::read_to_string(folder.join("Old.app/version")).expect("there"),
            "new"
        );
        assert!(!folder.join("New.app").exists());
        assert!(started.exists(), "the start command ran");
        let leftovers = std::fs::read_dir(&folder).expect("reads").count();
        assert_eq!(leftovers, 2, "only the app and the marker are left");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn quoting_survives_apostrophes() {
        assert_eq!(quoted(Path::new("/a/Peter's.app")), r"'/a/Peter'\''s.app'");
    }
}
