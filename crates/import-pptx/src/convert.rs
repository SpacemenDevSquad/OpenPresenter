//! Turning a PowerPoint file into a PDF with an installed app (ADR-0008).

use crate::PptxError;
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

/// A folder for the conversion, removed (with everything in it) when
/// dropped.
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    /// A new folder in the system's temporary folder. Folders left by an
    /// import that never finished (OpenPresenter crashed or was force-quit)
    /// are removed first.
    fn new() -> Result<Self, PptxError> {
        let parent = std::env::temp_dir();
        remove_leftovers(&parent, LEFTOVER_AGE);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = parent.join(format!("{FOLDER_PREFIX}{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|source| PptxError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(Self(path))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

/// The start of every conversion folder's name.
const FOLDER_PREFIX: &str = "openpresenter-pptx-";

/// A conversion folder older than this was left behind: no conversion
/// takes this long (each app stops after 15 minutes at most).
const LEFTOVER_AGE: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Removes conversion folders in `parent` last changed more than `age`
/// ago. Younger ones may belong to an import still running (here or in
/// another OpenPresenter), so they are left alone.
fn remove_leftovers(parent: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let is_ours = entry
            .file_name()
            .to_string_lossy()
            .starts_with(FOLDER_PREFIX);
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|elapsed| elapsed > age);
        if is_ours && old {
            match std::fs::remove_dir_all(entry.path()) {
                Ok(()) => {
                    tracing::info!(folder = %entry.path().display(), "removed a leftover conversion folder")
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't remove a leftover conversion folder")
                }
            }
        }
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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

// ---------------------------------------------------------------------------
// LibreOffice (every OS)
// ---------------------------------------------------------------------------

/// LibreOffice's `soffice` program, if it is installed.
fn libre_office() -> Option<PathBuf> {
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
fn libre_office_to_pdf(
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
fn file_url(path: &Path) -> String {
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

// ---------------------------------------------------------------------------
// PowerPoint (macOS and Windows)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod powerpoint {
    //! PowerPoint on macOS, scripted with AppleScript. It is sandboxed, and
    //! macOS doesn't let other apps into its own folder, but its sandbox
    //! lets it read and write files named `~$…` anywhere (how Office keeps
    //! its lock files). So the file is copied into OpenPresenter's own
    //! temporary folder as `~$slides.pptx`, and saved there as
    //! `~$slides.pdf`. (Its "save as PNG" does nothing when scripted, so
    //! it saves a PDF.)

    use super::{TempFolder, failure, read, run};
    use crate::PptxError;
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
}

#[cfg(target_os = "windows")]
mod powerpoint {
    //! PowerPoint on Windows, scripted through its COM interface from
    //! PowerShell, without showing a window.

    use super::{TempFolder, failure, read, run};
    use crate::PptxError;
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
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod powerpoint {
    //! There is no PowerPoint for this OS.

    use super::TempFolder;
    use crate::PptxError;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;

    pub(super) fn installed() -> bool {
        false
    }

    pub(super) fn to_pdf(
        _path: &Path,
        _folder: &TempFolder,
        _cancel: &AtomicBool,
    ) -> Result<Vec<u8>, PptxError> {
        Err(PptxError::NoConverter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_escape_spaces_and_odd_characters() {
        assert_eq!(
            file_url(Path::new("/tmp/My Slides/profile")),
            "file:///tmp/My%20Slides/profile"
        );
        assert_eq!(
            file_url(Path::new("C:\\Users\\Pat\\profile")),
            "file:///C:/Users/Pat/profile"
        );
    }

    #[test]
    fn leftover_folders_are_removed_but_nothing_else() {
        let parent =
            std::env::temp_dir().join(format!("openpresenter-leftovers-{}", std::process::id()));
        let leftover = parent.join(format!("{FOLDER_PREFIX}1-2"));
        let other = parent.join("someone-elses-folder");
        std::fs::create_dir_all(leftover.join("profile")).expect("makes a folder");
        std::fs::create_dir_all(&other).expect("makes a folder");
        std::fs::write(leftover.join("~$slides.pdf"), b"pdf").expect("writes");
        // Young folders are kept (an import may be running).
        remove_leftovers(&parent, LEFTOVER_AGE);
        assert!(leftover.exists());
        // Old ones go; other folders stay.
        remove_leftovers(&parent, std::time::Duration::ZERO);
        assert!(!leftover.exists());
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn temporary_folders_are_removed() {
        let folder = TempFolder::new().expect("makes a folder");
        let path = folder.path().to_path_buf();
        std::fs::write(path.join("file"), b"x").expect("writes");
        drop(folder);
        assert!(!path.exists());
    }
}
