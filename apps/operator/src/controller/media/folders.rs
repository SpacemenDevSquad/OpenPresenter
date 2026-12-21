//! The folders OpenPresenter keeps files in, as Settings shows them:
//! their size, opening them, and asking before a purge.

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

/// Asks before a purge; true when the user chose Purge.
pub(crate) fn ask_to_purge(title: &str, description: &str) -> bool {
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(description)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            "Purge".into(),
            "Cancel".into(),
        ))
        .show();
    matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Purge")
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/media/folders.rs"]
mod tests;
