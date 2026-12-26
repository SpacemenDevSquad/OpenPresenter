//! Installing on Windows: the installer, run quietly.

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
pub(crate) fn quoted(text: &Path) -> String {
    format!("'{}'", text.to_string_lossy().replace('\'', "''"))
}

pub(super) fn install_after_exit(prepared: &Prepared, restart: bool) -> Result<(), UpdateError> {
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
