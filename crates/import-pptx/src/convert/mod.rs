//! Turning a PowerPoint file into a PDF with an installed app (ADR-0008).

pub(crate) mod libre_office;
pub(crate) mod temp_folder;

#[cfg(target_os = "macos")]
mod powerpoint_macos;

#[cfg(target_os = "windows")]
mod powerpoint_windows;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod powerpoint_other;

use crate::PptxError;
use crate::convert::libre_office::{libre_office, libre_office_to_pdf};
use crate::convert::temp_folder::TempFolder;
#[cfg(target_os = "macos")]
use powerpoint_macos as powerpoint;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use powerpoint_other as powerpoint;
#[cfg(target_os = "windows")]
use powerpoint_windows as powerpoint;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

/// Which app the user prefers for drawing PowerPoint slides (Settings →
/// Deck, ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Engine {
    /// Microsoft PowerPoint (the default).
    #[default]
    PowerPoint,
    /// LibreOffice.
    LibreOffice,
}

/// The app that turns PowerPoint files into PDFs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Converter {
    /// Microsoft PowerPoint (macOS and Windows): the slides look exactly
    /// as in PowerPoint.
    PowerPoint,
    /// LibreOffice, at this `soffice` program: close to PowerPoint, but
    /// fonts and effects can differ.
    LibreOffice(PathBuf),
}

impl Converter {
    /// PowerPoint if it is installed, else LibreOffice, else `None`.
    pub fn find() -> Option<Self> {
        Self::find_preferring(Engine::PowerPoint)
    }

    /// The `preferred` app if it is installed, else the other one, else
    /// `None`.
    pub fn find_preferring(preferred: Engine) -> Option<Self> {
        let powerpoint = || powerpoint::installed().then_some(Self::PowerPoint);
        let libre_office = || libre_office().map(Self::LibreOffice);
        match preferred {
            Engine::PowerPoint => powerpoint().or_else(libre_office),
            Engine::LibreOffice => libre_office().or_else(powerpoint),
        }
    }

    /// Whether `engine` is installed on this computer.
    pub fn installed(engine: Engine) -> bool {
        match engine {
            Engine::PowerPoint => powerpoint::installed(),
            Engine::LibreOffice => libre_office().is_some(),
        }
    }

    /// The app's name, for messages.
    pub fn name(&self) -> &'static str {
        match self {
            Self::PowerPoint => "PowerPoint",
            Self::LibreOffice(_) => "LibreOffice",
        }
    }

    /// The file at `path` as PDF bytes, one page per slide. Setting
    /// `cancel` stops the app and returns [`PptxError::Cancelled`].
    pub(crate) fn to_pdf(&self, path: &Path, cancel: &AtomicBool) -> Result<Vec<u8>, PptxError> {
        let folder = TempFolder::new()?;
        match self {
            Self::PowerPoint => powerpoint::to_pdf(path, &folder, cancel),
            Self::LibreOffice(soffice) => libre_office_to_pdf(soffice, path, &folder, cancel),
        }
    }
}

/// Reads a file, as a [`PptxError`] if it can't be read.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, PptxError> {
    std::fs::read(path).map_err(|source| PptxError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// The text of a finished program's error output, for messages.
pub(crate) fn failure(output: &std::process::Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if text.is_empty() {
        format!("it stopped with {}", output.status)
    } else {
        text
    }
}

/// Runs `command` (the app doing the conversion) to the end, checking
/// `cancel` ten times a second: when it is set, the program is stopped and
/// [`PptxError::Cancelled`] returned.
pub(crate) fn run(
    mut command: Command,
    app: &'static str,
    cancel: &AtomicBool,
) -> Result<std::process::Output, PptxError> {
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| PptxError::Convert {
            app,
            reason: error.to_string(),
        })?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(PptxError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(error) => {
                return Err(PptxError::Convert {
                    app,
                    reason: error.to_string(),
                });
            }
        }
    }
    child
        .wait_with_output()
        .map_err(|error| PptxError::Convert {
            app,
            reason: error.to_string(),
        })
}

#[cfg(test)]
#[path = "../../tests/unit/convert.rs"]
mod tests;
