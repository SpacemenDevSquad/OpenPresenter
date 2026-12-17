//! Converting with LibreOffice.

use crate::PptxError;
use crate::convert::temp_folder::TempFolder;
use crate::convert::{failure, read, run};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

/// LibreOffice's `soffice` program, if it is installed.
pub(crate) fn libre_office() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        candidates.push("/Applications/LibreOffice.app/Contents/MacOS/soffice".into());
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(
                PathBuf::from(home).join("Applications/LibreOffice.app/Contents/MacOS/soffice"),
            );
        }
    }
    if cfg!(target_os = "windows") {
        for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(folder) = std::env::var_os(variable) {
                candidates.push(PathBuf::from(folder).join("LibreOffice\\program\\soffice.exe"));
            }
        }
    }
    // Anywhere on the PATH (how Linux installs it).
    if let Some(path) = std::env::var_os("PATH") {
        for folder in std::env::split_paths(&path) {
            for name in ["soffice", "libreoffice", "soffice.exe"] {
                candidates.push(folder.join(name));
            }
        }
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

/// Converts with LibreOffice, without showing it. It uses its own settings
/// folder inside `folder`, so it works even while LibreOffice is open.
pub(crate) fn libre_office_to_pdf(
    soffice: &Path,
    path: &Path,
    folder: &TempFolder,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, PptxError> {
    let profile = folder.path().join("profile");
    let mut command = Command::new(soffice);
    command
        .arg(format!("-env:UserInstallation={}", file_url(&profile)))
        .args([
            "--headless",
            "--norestore",
            "--convert-to",
            "pdf",
            "--outdir",
        ])
        .arg(folder.path())
        .arg(path);
    let output = run(command, "LibreOffice", cancel)?;
    let stem = path.file_stem().unwrap_or_default();
    let pdf = folder.path().join(stem).with_extension("pdf");
    if !output.status.success() || !pdf.is_file() {
        return Err(PptxError::Convert {
            app: "LibreOffice",
            reason: failure(&output),
        });
    }
    read(&pdf)
}

/// `path` as a `file://` URL, as LibreOffice's `-env:` option expects.
pub(crate) fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from(if text.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => {
                url.push(char::from(byte));
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}
