//! Putting a release's files in the web-files folder, reading which
//! version is there and the browsers it needs, and deleting them.

use super::releases::{MAX_ZIP_BYTES, download};
use super::{Progress, Release, WebRemoteError};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// The file every build of the remote has at its top, with its version.
const VERSION_FILE: &str = "version.json";
/// The page browsers open.
const FRONT_PAGE: &str = "index.html";

#[derive(Deserialize)]
struct VersionFile {
    version: String,
    /// The oldest version of each browser the build works in, by the
    /// browser's name in lowercase: `{"chrome":"90","safari":"14.1"}`.
    #[serde(default)]
    browsers: BTreeMap<String, String>,
}

fn version_file(folder: &Path) -> Option<VersionFile> {
    let text = std::fs::read(folder.join(VERSION_FILE)).ok()?;
    let file: VersionFile = serde_json::from_slice(&text).ok()?;
    folder.join(FRONT_PAGE).is_file().then_some(file)
}

/// The version of the web remote in `folder`, or `None` when there is none.
pub fn installed_version(folder: &Path) -> Option<String> {
    version_file(folder).map(|file| file.version)
}

/// The oldest version of each browser the web remote in `folder` works in,
/// as its build says, in alphabetical order of the browsers' names
/// ("chrome", "90"). Empty when there is none, or it doesn't say. Anything
/// but a short lowercase name and a version of digits and dots is left
/// out: it came from a download.
pub fn installed_browsers(folder: &Path) -> Vec<(String, String)> {
    let Some(file) = version_file(folder) else {
        return Vec::new();
    };
    file.browsers
        .into_iter()
        .filter(|(name, version)| {
            (1..=20).contains(&name.len())
                && name.bytes().all(|byte| byte.is_ascii_lowercase())
                && (1..=12).contains(&version.len())
                && version
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b'.')
        })
        .collect()
}

/// Downloads `release` and puts its files in `folder` in place of what was
/// there, telling `progress` how far it is. Returns the version now
/// installed. Blocking.
///
/// The files are unpacked beside `folder` first and swapped in only once
/// all are there, so a cut-short download leaves the old ones working.
pub fn install(
    release: &Release,
    folder: &Path,
    mut progress: impl FnMut(Progress),
) -> Result<String, WebRemoteError> {
    let zip = download(release, |done| progress(Progress::Downloading(done)))?;
    unpack(&zip, folder, |done| progress(Progress::Unpacking(done)))
}

/// Unpacks the zip `bytes` into `folder` in place of what was there.
/// `progress` hears how many of its files are written (0 to 1).
pub(crate) fn unpack(
    bytes: &[u8],
    folder: &Path,
    progress: impl FnMut(f32),
) -> Result<String, WebRemoteError> {
    let partial = beside(folder, "partial");
    let old = beside(folder, "old");
    let _ = std::fs::remove_dir_all(&partial);
    let unpacked = extract(bytes, &partial, progress).and_then(|()| {
        installed_version(&partial).ok_or_else(|| {
            WebRemoteError::Damaged(format!("it has no {FRONT_PAGE} or {VERSION_FILE}"))
        })
    });
    let version = match unpacked {
        Ok(version) => version,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&partial);
            return Err(error);
        }
    };
    let _ = std::fs::remove_dir_all(&old);
    if folder.exists() {
        std::fs::rename(folder, &old)?;
    }
    std::fs::rename(&partial, folder)?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(version)
}

/// Writes every file in the zip under `into`. Names that would leave it
/// (`../`, absolute paths) are refused, and so is a zip that would unpack
/// to far more than any web remote, in case it is a zip bomb.
fn extract(bytes: &[u8], into: &Path, mut progress: impl FnMut(f32)) -> Result<(), WebRemoteError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| WebRemoteError::Damaged(error.to_string()))?;
    let mut written = 0u64;
    let count = archive.len();
    for index in 0..count {
        progress(index as f32 / count as f32);
        let mut entry = archive
            .by_index(index)
            .map_err(|error| WebRemoteError::Damaged(error.to_string()))?;
        let Some(name) = entry.enclosed_name() else {
            return Err(WebRemoteError::Damaged(
                "a file in it is outside its folder".to_owned(),
            ));
        };
        let path = into.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut contents = Vec::new();
        let left = MAX_ZIP_BYTES.saturating_sub(written);
        (&mut entry).take(left + 1).read_to_end(&mut contents)?;
        written += contents.len() as u64;
        if written > MAX_ZIP_BYTES {
            return Err(WebRemoteError::Damaged("it unpacks to too much".to_owned()));
        }
        std::fs::write(&path, contents)?;
    }
    progress(1.0);
    Ok(())
}

/// Deletes the web remote's files.
pub fn delete(folder: &Path) -> Result<(), WebRemoteError> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// `web-files.partial` beside `web-files`.
fn beside(folder: &Path, suffix: &str) -> PathBuf {
    let mut name = folder.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{suffix}"));
    folder.with_file_name(name)
}

#[cfg(test)]
#[path = "../../tests/unit/web_remote/installing.rs"]
mod tests;
