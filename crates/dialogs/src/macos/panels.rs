//! Open and save panels.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use super::{path_of, url_of};
use crate::FileDialog;
use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{MainThreadMarker, NSArray, NSString};
use std::path::PathBuf;

/// What an open panel picks.
pub(crate) enum Pick {
    File,
    Files,
    Folder,
}

/// Shows an open panel and returns what was picked: nothing if it was
/// cancelled, or if this isn't the main thread.
pub(crate) fn open(dialog: &FileDialog, pick: Pick) -> Vec<PathBuf> {
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!(title = %dialog.title, "a file dialog can only be shown on the main thread");
        return Vec::new();
    };
    // SAFETY: on the main thread (checked above). The panel is set up and
    // run there; `runModal` returns after it closes, and the URLs it
    // returns are retained while they are read.
    unsafe {
        let panel = NSOpenPanel::openPanel(main_thread);
        let folder = matches!(pick, Pick::Folder);
        panel.setCanChooseFiles(!folder);
        panel.setCanChooseDirectories(folder);
        panel.setCanCreateDirectories(folder);
        panel.setAllowsMultipleSelection(matches!(pick, Pick::Files));
        set_up(&panel, dialog);
        if panel.runModal() != NSModalResponseOK {
            return Vec::new();
        }
        panel.URLs().iter().filter_map(path_of).collect()
    }
}

/// Shows a save panel and returns where to save: `None` if it was
/// cancelled, or if this isn't the main thread.
pub(crate) fn save(dialog: &FileDialog) -> Option<PathBuf> {
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!(title = %dialog.title, "a file dialog can only be shown on the main thread");
        return None;
    };
    // SAFETY: as in `open`.
    unsafe {
        let panel = NSSavePanel::savePanel(main_thread);
        panel.setCanCreateDirectories(true);
        set_up(&panel, dialog);
        if let Some(name) = &dialog.file_name {
            panel.setNameFieldStringValue(&NSString::from_str(name));
        }
        if panel.runModal() != NSModalResponseOK {
            return None;
        }
        let url = panel.URL()?;
        path_of(&url)
    }
}

/// The title, file types and starting folder, the same for both panels.
///
/// # Safety
///
/// Call on the main thread, before the panel runs.
unsafe fn set_up(panel: &NSSavePanel, dialog: &FileDialog) {
    let extensions = dialog.all_extensions();
    // SAFETY: the caller is on the main thread. `setAllowedFileTypes:` is
    // deprecated, but it is the one that macOS 10.15 has; the panel copies
    // the array.
    unsafe {
        panel.setTitle(Some(&NSString::from_str(&dialog.title)));
        if !extensions.is_empty() {
            let types: Vec<Retained<NSString>> = extensions
                .iter()
                .map(|extension| NSString::from_str(extension))
                .collect();
            #[allow(deprecated)]
            panel.setAllowedFileTypes(Some(&NSArray::from_vec(types)));
        }
        if let Some(directory) = &dialog.directory {
            panel.setDirectoryURL(Some(&url_of(directory)));
        }
    }
}
