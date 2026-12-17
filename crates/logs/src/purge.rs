//! How much room logs take, and deleting them.

use crate::crashes::CRASH_PLACE;
use crate::log_folder::{CRASH_SUFFIX, LOG_SUFFIX, folder, newest};
use std::fs;
use std::path::Path;

/// How many bytes the logs folder holds.
pub fn size() -> u64 {
    let Some(folder) = folder() else {
        return 0;
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
        .sum()
}

/// Deletes every log and crash file except the logs being written now: this
/// program's own and the newest output engine log. Returns how many were
/// deleted. A file that can't be deleted (one still open, on Windows) is
/// left.
pub fn purge() -> std::io::Result<usize> {
    let Some(folder) = folder() else {
        return Ok(0);
    };
    let own = CRASH_PLACE.get().and_then(|(_, _, _, log)| log.as_deref());
    let in_use_output = newest(&folder, &format!("_output{LOG_SUFFIX}"));
    purge_in(&folder, &[own, in_use_output.as_deref()])
}

fn purge_in(folder: &Path, keep: &[Option<&Path>]) -> std::io::Result<usize> {
    let mut removed = 0;
    for entry in fs::read_dir(folder)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let ours = name.ends_with(LOG_SUFFIX) || name.ends_with(CRASH_SUFFIX);
        let in_use = keep.iter().flatten().any(|kept| *kept == path);
        if ours && !in_use && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
#[path = "../tests/unit/purge.rs"]
mod tests;
