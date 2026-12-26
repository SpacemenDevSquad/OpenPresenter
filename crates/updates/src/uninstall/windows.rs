//! Uninstalling on Windows: the installer's own uninstaller, which also
//! removes the Start menu entry and file types.

use crate::UpdateError;
use crate::install::failed;
use crate::install::windows::quoted;
use std::path::{Path, PathBuf};

/// The uninstaller Inno Setup leaves in the install folder, one up from
/// `bin\openpresenter.exe`.
const UNINSTALLER: &str = "unins000.exe";

pub(super) fn find() -> Result<PathBuf, UpdateError> {
    let program = std::env::current_exe().map_err(failed("couldn't find OpenPresenter"))?;
    program
        .parent()
        .and_then(Path::parent)
        .map(|folder| folder.join(UNINSTALLER))
        .filter(|uninstaller| uninstaller.is_file())
        .ok_or(UpdateError::NotInstalled)
}

/// A PowerShell list of `paths`.
fn list(paths: &[PathBuf]) -> String {
    let quoted: Vec<String> = paths.iter().map(|path| quoted(path)).collect();
    format!("@({})", quoted.join(","))
}

pub(super) fn remove_after_exit(
    installed: &Path,
    remove: &[PathBuf],
    remove_if_empty: &[PathBuf],
) -> Result<(), UpdateError> {
    use std::os::windows::process::CommandExt;
    // Wait for OpenPresenter and its output engine to end (files in use
    // can't be deleted), delete the files, then run the uninstaller,
    // which asks Windows for permission if it needs it.
    let script = format!(
        "Wait-Process -Id {} -ErrorAction SilentlyContinue; \
         Wait-Process -Name openpresenter-output -Timeout 10 -ErrorAction SilentlyContinue; \
         Start-Sleep -Seconds 1; \
         foreach ($path in {}) {{ Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction SilentlyContinue }}; \
         foreach ($path in {}) {{ if ((Test-Path -LiteralPath $path) -and -not (Get-ChildItem -LiteralPath $path -Force)) \
             {{ Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue }} }}; \
         Start-Process -FilePath {} -ArgumentList '/SILENT','/SUPPRESSMSGBOXES','/NORESTART'",
        std::process::id(),
        list(remove),
        list(remove_if_empty),
        quoted(installed),
    );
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
        .map_err(failed("couldn't start uninstalling"))
}
