//! Converting with PowerPoint on Windows.

use super::{failure, read, run};
use crate::PptxError;
use crate::convert::temp_folder::TempFolder;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// Keeps PowerShell's console window from flashing up.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Opens the file read-only and hidden, saves it as a PDF
/// (ppSaveAsPDF = 32), and quits PowerPoint if nothing else is open.
/// The paths come in environment variables, so no quoting is needed.
const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
        $app = New-Object -ComObject PowerPoint.Application; \
        $presentation = $app.Presentations.Open($env:OPENPRESENTER_IN, -1, 0, 0); \
        $presentation.SaveAs($env:OPENPRESENTER_OUT, 32); \
        $presentation.Close(); \
        if ($app.Presentations.Count -eq 0) { $app.Quit() }";

pub(super) fn installed() -> bool {
    std::process::Command::new("reg")
        .args(["query", r"HKCR\PowerPoint.Application"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|output| output.status.success())
}

pub(super) fn to_pdf(
    path: &Path,
    folder: &TempFolder,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, PptxError> {
    let input = std::path::absolute(path).map_err(|source| PptxError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let pdf = folder.path().join("slides.pdf");
    let mut command = std::process::Command::new("powershell");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("OPENPRESENTER_IN", &input)
        .env("OPENPRESENTER_OUT", &pdf)
        .creation_flags(CREATE_NO_WINDOW);
    let output = run(command, "PowerPoint", cancel)?;
    if !output.status.success() || !pdf.is_file() {
        return Err(PptxError::Convert {
            app: "PowerPoint",
            reason: failure(&output),
        });
    }
    read(&pdf)
}
