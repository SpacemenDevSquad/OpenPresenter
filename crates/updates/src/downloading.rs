//! Downloading an update, and checking its signature.

use crate::checking::Download;
use crate::error::UpdateError;
use crate::source::{PUBLIC_KEY, public_key};
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Numbers the unfinished files: one that was canceled may still be waiting
/// for the network when the next download starts.
static NEXT_PARTIAL: AtomicU32 = AtomicU32::new(0);

/// Reads `reader` (a downloaded file) to its end and checks it against the
/// developer's `signature` from the manifest.
pub fn verify_download(reader: impl Read, signature: &str) -> Result<(), UpdateError> {
    verify_stream(reader, signature, &public_key(PUBLIC_KEY)?)
}

/// Where downloaded updates wait to be installed: OpenPresenter's cache
/// folder (`~/Library/Caches/OpenPresenter/Updates` on macOS,
/// `%LOCALAPPDATA%\OpenPresenter\Updates` on Windows,
/// `~/.cache/openpresenter/updates` elsewhere).
pub fn download_folder() -> Option<PathBuf> {
    let home = |name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(target_os = "macos") {
        home("HOME").map(|home| home.join("Library/Caches/OpenPresenter/Updates"))
    } else if cfg!(windows) {
        home("LOCALAPPDATA").map(|local| local.join("OpenPresenter").join("Updates"))
    } else {
        home("XDG_CACHE_HOME")
            .filter(|folder| folder.is_absolute())
            .or_else(|| home("HOME").map(|home| home.join(".cache")))
            .map(|cache| cache.join("openpresenter").join("updates"))
    }
}

/// Downloads `download` into `folder`, checking its signature as it
/// arrives; a file that doesn't match is deleted. `progress` hears the
/// bytes so far and the total, and can stop the download
/// ([`UpdateError::Canceled`]). Blocking: as long as the download takes.
pub fn download(
    download: &Download,
    folder: &Path,
    progress: impl FnMut(u64, u64) -> ControlFlow<()>,
) -> Result<PathBuf, UpdateError> {
    download_with(
        download,
        folder,
        &public_key(PUBLIC_KEY)?,
        progress,
        |url| {
            let response = https::agent(None)
                .get(url)
                .call()
                .map_err(|error| UpdateError::Network(error.to_string()))?;
            Ok(Box::new(response.into_body().into_reader()))
        },
    )
}

/// [`download`], with the key and the way the file is fetched given (so
/// tests needn't use the network).
fn download_with(
    download: &Download,
    folder: &Path,
    key: &minisign_verify::PublicKey,
    mut progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    fetch: impl FnOnce(&str) -> Result<Box<dyn Read>, UpdateError>,
) -> Result<PathBuf, UpdateError> {
    let signature = minisign_verify::Signature::decode(&download.signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|_| UpdateError::BadSignature)?;
    // The file's own name from its address, with nothing that could reach
    // outside the folder.
    let name: String = download
        .url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let name = if name.trim_matches('.').is_empty() {
        "update".to_string()
    } else {
        name
    };
    let failed = |error: std::io::Error| UpdateError::Install(error.to_string());
    std::fs::create_dir_all(folder).map_err(failed)?;
    let path = folder.join(&name);
    let partial = folder.join(format!(
        "{name}.{}.part",
        NEXT_PARTIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut reader = fetch(&download.url)?;
        let mut file = std::fs::File::create(&partial).map_err(failed)?;
        let mut buffer = vec![0u8; 256 * 1024];
        let mut received = 0u64;
        loop {
            let read = reader
                .read(&mut buffer)
                .map_err(|error| UpdateError::Network(error.to_string()))?;
            if read == 0 {
                break;
            }
            received += read as u64;
            if received > download.size {
                return Err(UpdateError::Damaged(
                    "the download is bigger than it should be".into(),
                ));
            }
            verifier.update(&buffer[..read]);
            file.write_all(&buffer[..read]).map_err(failed)?;
            if progress(received, download.size).is_break() {
                return Err(UpdateError::Canceled);
            }
        }
        if received != download.size {
            return Err(UpdateError::Network(
                "the download stopped before the end".into(),
            ));
        }
        verifier.finalize().map_err(|_| UpdateError::BadSignature)?;
        file.sync_all().map_err(failed)?;
        std::fs::rename(&partial, &path).map_err(failed)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    Ok(path)
}

fn verify_stream(
    mut reader: impl Read,
    signature: &str,
    key: &minisign_verify::PublicKey,
) -> Result<(), UpdateError> {
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| UpdateError::Damaged(error.to_string()))?;
        if read == 0 {
            break;
        }
        verifier.update(&buffer[..read]);
    }
    verifier.finalize().map_err(|_| UpdateError::BadSignature)
}

#[cfg(test)]
#[path = "../tests/unit/downloading.rs"]
mod tests;
