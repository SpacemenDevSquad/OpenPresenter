//! Linux: the open and save dialogs of the desktop, through its file
//! chooser portal (xdg-desktop-portal), so they look like the desktop's
//! own on GNOME, KDE and others, and work in Flatpak and on Wayland.
//!
//! The portal is asked over D-Bus and this waits for its answer. It has
//! no message boxes: the app draws those itself.

use crate::FileDialog;
use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use std::path::{Path, PathBuf};

/// What an open dialog picks.
pub(crate) enum Pick {
    File,
    Files,
    Folder,
}

/// Shows an open dialog and returns what was picked: nothing if it was
/// cancelled or there is no portal.
pub(crate) fn open(dialog: &FileDialog, pick: Pick) -> Vec<PathBuf> {
    let request = async {
        let folder = matches!(pick, Pick::Folder);
        let filters = if folder { Vec::new() } else { filters(dialog) };
        SelectedFiles::open_file()
            .title(dialog.title.as_str())
            .modal(true)
            .multiple(matches!(pick, Pick::Files))
            .directory(folder)
            .filters(filters)
            .current_folder::<&Path>(dialog.directory.as_deref())?
            .send()
            .await?
            .response()
    };
    match pollster::block_on(request) {
        Ok(selected) => paths_of(&selected),
        Err(error) => {
            log_unless_cancelled(&error);
            Vec::new()
        }
    }
}

/// Shows a save dialog and returns where to save: `None` if it was
/// cancelled or there is no portal.
pub(crate) fn save(dialog: &FileDialog) -> Option<PathBuf> {
    let request = async {
        SelectedFiles::save_file()
            .title(dialog.title.as_str())
            .modal(true)
            .current_name(dialog.file_name.as_deref())
            .filters(filters(dialog))
            .current_folder::<&Path>(dialog.directory.as_deref())?
            .send()
            .await?
            .response()
    };
    match pollster::block_on(request) {
        Ok(selected) => {
            let path = paths_of(&selected).into_iter().next()?;
            Some(with_extension(
                path,
                dialog.all_extensions().first().copied(),
            ))
        }
        Err(error) => {
            log_unless_cancelled(&error);
            None
        }
    }
}

/// The filters as the portal wants them: a name and a pattern for each
/// extension.
fn filters(dialog: &FileDialog) -> Vec<FileFilter> {
    dialog
        .filters
        .iter()
        .map(|filter| {
            filter
                .extensions
                .iter()
                .fold(FileFilter::new(&filter.name), |portal_filter, extension| {
                    portal_filter.glob(&format!("*.{extension}"))
                })
        })
        .collect()
}

/// The files picked, as paths. Anything that isn't a local file is left
/// out.
fn paths_of(selected: &SelectedFiles) -> Vec<PathBuf> {
    selected
        .uris()
        .iter()
        .filter_map(|uri| path_of_file_uri(uri.as_str()))
        .collect()
}

/// The path in a `file://` URI, with its escaped characters (`%20` and
/// so on) turned back into bytes. `None` for any other kind of URI.
fn path_of_file_uri(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let escaped = uri.strip_prefix("file://")?;
    // A host may come before the path ("file://localhost/home/…").
    let escaped = &escaped[escaped.find('/')?..];
    let mut bytes = Vec::with_capacity(escaped.len());
    let mut rest = escaped.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        if byte == b'%'
            && let [high, low, after @ ..] = after
            && let (Some(high), Some(low)) = (hex_digit(*high), hex_digit(*low))
        {
            bytes.push(high * 16 + low);
            rest = after;
            continue;
        }
        bytes.push(byte);
        rest = after;
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

fn hex_digit(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// `path`, with `extension` added if it has none: the portal doesn't add
/// it, unlike macOS and Windows.
fn with_extension(path: PathBuf, extension: Option<&str>) -> PathBuf {
    match extension {
        Some(extension) if Path::extension(&path).is_none() => path.with_extension(extension),
        _ => path,
    }
}

/// Cancelling is an answer, not a failure; anything else is logged.
fn log_unless_cancelled(error: &ashpd::Error) {
    if !matches!(
        error,
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)
    ) {
        tracing::warn!(%error, "the file dialog failed");
    }
}

#[cfg(test)]
#[path = "../tests/unit/linux.rs"]
mod tests;
