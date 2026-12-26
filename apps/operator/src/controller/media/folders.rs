//! The folders OpenPresenter keeps files in, as Settings → Media shows
//! them: their size, opening them, and asking before a purge.

use crate::controller::Controller;
use crate::messages::{Answer, Level, Message, two};
use model::{MediaState, StoredMedia};

impl Controller {
    /// Settings → Media is shown: the video settings and every folder's
    /// size.
    pub fn show_media_settings(&self) {
        self.show_video_settings();
        self.show_image_settings();
        self.show_sound_settings();
        self.show_font_settings();
        self.show_scripture_settings();
    }
}

/// Where a video or sound that came inside a file goes, relative to the
/// media folder: in its kind's folder (`videos` or `sounds`), or that
/// folder's `converting` folder while it waits, under its own file name.
/// Only the file name is taken from the file, so it can't put one
/// anywhere else. `None` without a file name.
pub(crate) fn carried_file(media: &StoredMedia) -> Option<String> {
    let name = std::path::Path::new(&media.file).file_name()?.to_str()?;
    let folder = media.kind.folder();
    Some(if media.state == MediaState::Converting {
        format!("{folder}/{}/{name}", media::CONVERTING_FOLDER)
    } else {
        format!("{folder}/{name}")
    })
}

/// How many bytes the files in `folder` (and its folders) take.
pub(crate) fn folder_size(folder: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => folder_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

/// A size for people: "0 bytes", "820 KB", "1.4 GB".
pub(crate) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut size = bytes as f64 / 1000.0;
    let mut unit = 0;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if size < 10.0 {
        format!("{size:.1} {}", UNITS[unit])
    } else {
        format!("{size:.0} {}", UNITS[unit])
    }
}

/// Shows `folder` in Finder (or the file manager), making it first if
/// needed; says so if that fails. `what` names it in the message ("video").
pub(crate) fn open_folder(folder: Result<std::path::PathBuf, database::DbError>, what: &str) {
    let opened = folder
        .map_err(|error| error.to_string())
        .and_then(|folder| {
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            crate::controller::files::powerpoint::open_link(&folder.to_string_lossy())
                .map_err(|error| error.to_string())
        });
    if let Err(error) = opened {
        crate::controller::window::show_error(&format!("Couldn't open the {what} folder"), &error);
    }
}

impl Controller {
    /// Asks before a purge, and purges only if the user chose Purge.
    pub(crate) fn ask_to_purge(
        &mut self,
        title: &str,
        description: &str,
        purge: impl FnOnce(&mut Controller) + 'static,
    ) {
        let message =
            Message::new(Level::Warning, title, description).with_buttons(two("Purge", "Cancel"));
        self.ask(message, |controller, answer| {
            if answer == Answer::First {
                purge(controller);
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/media/folders.rs"]
mod tests;
