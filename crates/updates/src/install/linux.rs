//! Installing on Linux: the new AppImage beside the old one.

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

pub(super) fn install_after_exit(prepared: &Prepared, restart: bool) -> Result<(), UpdateError> {
    let start = if restart {
        format!("nohup {} >/dev/null 2>&1 &", quoted(&prepared.installed))
    } else {
        String::new()
    };
    start_swap(prepared, &start)
}
