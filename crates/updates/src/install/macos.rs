//! Installing on macOS: the new `.app`, checked, beside the old one.

use super::{Prepared, failed, quoted, start_swap};
use crate::UpdateError;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The `.app` this program runs from.
pub(crate) fn installed_app() -> Result<PathBuf, UpdateError> {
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
pub(super) fn prepare_for(downloaded: &Path, installed: PathBuf) -> Result<Prepared, UpdateError> {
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

pub(super) fn install_after_exit(prepared: &Prepared, restart: bool) -> Result<(), UpdateError> {
    let start = if restart {
        format!("open {}", quoted(&prepared.installed))
    } else {
        String::new()
    };
    start_swap(prepared, &start)
}
