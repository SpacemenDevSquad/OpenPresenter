//! Converting with PowerPoint on macOS.

use super::{failure, read, run};
use crate::PptxError;
use crate::convert::temp_folder::TempFolder;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const APP: &str = "Microsoft PowerPoint.app";

/// The script: opens the file, saves it as a PDF, closes it, and quits
/// PowerPoint if it wasn't already open.
const SCRIPT: &str = r#"
on run argv
    set inFile to POSIX file (item 1 of argv)
    set outPath to (POSIX file (item 2 of argv)) as string
    set wasRunning to application "Microsoft PowerPoint" is running
    with timeout of 900 seconds
        tell application "Microsoft PowerPoint"
            open inFile
            set thePresentation to active presentation
            save thePresentation in outPath as save as PDF
            close thePresentation saving no
            if not wasRunning then quit
        end tell
    end timeout
end run
"#;

pub(super) fn installed() -> bool {
    app_folders().iter().any(|folder| folder.join(APP).is_dir())
}

fn app_folders() -> Vec<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        folders.push(PathBuf::from(home).join("Applications"));
    }
    folders
}

pub(super) fn to_pdf(
    path: &Path,
    folder: &TempFolder,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, PptxError> {
    let extension = path.extension().unwrap_or_else(|| "pptx".as_ref());
    let input = folder.path().join("~$slides").with_extension(extension);
    std::fs::copy(path, &input).map_err(|source| PptxError::Io {
        path: input.clone(),
        source,
    })?;
    let pdf = folder.path().join("~$slides.pdf");
    let mut command = std::process::Command::new("/usr/bin/osascript");
    command.arg("-e").arg(SCRIPT).arg(&input).arg(&pdf);
    let output = run(command, "PowerPoint", cancel)?;
    if !output.status.success() || !pdf.is_file() {
        return Err(PptxError::Convert {
            app: "PowerPoint",
            reason: failure(&output),
        });
    }
    read(&pdf)
}
