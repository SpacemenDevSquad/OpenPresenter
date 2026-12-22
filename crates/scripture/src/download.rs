//! Downloading a whole translation.

use crate::bible::{Translation, folder_name, write_bible};
use crate::error::ScriptureError;
use crate::source::{API, MAX_TRANSLATION_BYTES, agent, network};
use std::io::Read;
use std::path::Path;

/// Downloads translation `id` (one file, about 8 MB) and keeps it as
/// `<scripture_folder>/<id>/bible.bin` (ADR-0022). `progress` hears the
/// bytes so far and the total, if the website gave one. Blocking: as long
/// as the download takes.
pub fn download_translation(
    id: &str,
    scripture_folder: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Translation, ScriptureError> {
    let id = folder_name(id).ok_or_else(|| ScriptureError::BadId(id.to_string()))?;
    let response = agent()
        .get(format!("{API}/{id}/complete.simple.json"))
        .call()
        .map_err(network)?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok());
    let mut reader = response
        .into_body()
        .into_reader()
        .take(MAX_TRANSLATION_BYTES);
    let mut bytes = Vec::with_capacity(total.unwrap_or(0).min(MAX_TRANSLATION_BYTES) as usize);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| ScriptureError::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        progress(bytes.len() as u64, total);
    }
    let bible = crate::convert::convert(&bytes)?;
    if bible.translation.id != id {
        return Err(ScriptureError::Damaged(format!(
            "asked for {id}, got {}",
            bible.translation.id
        )));
    }
    write_bible(scripture_folder, &bible)?;
    Ok(bible.translation)
}

#[cfg(test)]
#[path = "../tests/unit/download.rs"]
mod tests;
