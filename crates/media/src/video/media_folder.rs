//! Keeping the media folder tidy.

use model::MediaId;
use std::path::Path;

/// The media folder's folder for copies waiting to be converted.
pub const CONVERTING_FOLDER: &str = "converting";

/// Deletes a converted video's waiting copy (`file`, relative to the media
/// folder), and the `converting` folder once it is empty (ADR-0011).
pub fn remove_waiting_copy(media_folder: &Path, file: &str) {
    match std::fs::remove_file(media_folder.join(file)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, file, "couldn't delete a converted video's copy"),
    }
    // Only removed once empty (another video may be waiting).
    let _ = std::fs::remove_dir(media_folder.join(CONVERTING_FOLDER));
}

/// Tidies the media folder at startup (ADR-0011), after a crash or a forced
/// quit: deletes half-written files, waiting copies and videos the
/// database doesn't know (`recorded` answers, for a video's name, the file
/// it is recorded with), and the `converting` folder once it is empty.
/// Returns how many files were deleted. Only call it while nothing is being
/// added or converted.
pub fn tidy_media_folder(
    media_folder: &Path,
    recorded: impl Fn(&MediaId) -> Option<String>,
) -> usize {
    let mut deleted = 0;
    let mut tidy = |folder: &Path, prefix: &str| {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let half_written = name.ends_with(".partial");
            let known = name
                .split('.')
                .next()
                .and_then(MediaId::from_hex)
                .and_then(|id| recorded(&id))
                .is_some_and(|file| file == format!("{prefix}{name}"));
            if (half_written || !known) && std::fs::remove_file(&path).is_ok() {
                tracing::info!(file = name, "removed a leftover video file");
                deleted += 1;
            }
        }
    };
    tidy(
        &media_folder.join(CONVERTING_FOLDER),
        &format!("{CONVERTING_FOLDER}/"),
    );
    tidy(media_folder, "");
    let _ = std::fs::remove_dir(media_folder.join(CONVERTING_FOLDER));
    deleted
}

#[cfg(test)]
#[path = "../../tests/unit/video/media_folder.rs"]
mod tests;
