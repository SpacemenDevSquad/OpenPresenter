//! The open and save dialogs (`IFileOpenDialog`, `IFileSaveDialog`).

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

use super::{Com, path_of};
use crate::FileDialog;
use std::path::PathBuf;
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IBindCtx};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
    IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName,
};
use windows::core::{HSTRING, PCWSTR};

/// What an open dialog picks.
pub(crate) enum Pick {
    File,
    Files,
    Folder,
}

/// Shows an open dialog and returns what was picked: nothing if it was
/// cancelled or failed.
pub(crate) fn open(dialog: &FileDialog, pick: Pick) -> Vec<PathBuf> {
    let _com = Com::start();
    match show_open(dialog, pick) {
        Ok(paths) => paths,
        Err(error) => {
            log_unless_cancelled(&error);
            Vec::new()
        }
    }
}

/// Shows a save dialog and returns where to save: `None` if it was
/// cancelled or failed.
pub(crate) fn save(dialog: &FileDialog) -> Option<PathBuf> {
    let _com = Com::start();
    match show_save(dialog) {
        Ok(path) => path,
        Err(error) => {
            log_unless_cancelled(&error);
            None
        }
    }
}

fn show_open(dialog: &FileDialog, pick: Pick) -> windows::core::Result<Vec<PathBuf>> {
    // SAFETY: COM is started on this thread (`open`). The dialog object is
    // created, set up and shown here, and released when dropped; the
    // strings it is given outlive the calls (see `set_up`).
    unsafe {
        let file_dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = file_dialog.GetOptions()? | FOS_FORCEFILESYSTEM;
        match pick {
            Pick::File => {}
            Pick::Files => options |= FOS_ALLOWMULTISELECT,
            Pick::Folder => options |= FOS_PICKFOLDERS,
        }
        file_dialog.SetOptions(options)?;
        let filters = if matches!(pick, Pick::Folder) {
            Filters::default()
        } else {
            Filters::of(dialog)
        };
        set_up(&file_dialog, dialog, &filters)?;
        file_dialog.Show(None)?;
        let results = file_dialog.GetResults()?;
        let mut paths = Vec::new();
        for index in 0..results.GetCount()? {
            if let Some(path) = path_of(&results.GetItemAt(index)?) {
                paths.push(path);
            }
        }
        Ok(paths)
    }
}

fn show_save(dialog: &FileDialog) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: as in `show_open`.
    unsafe {
        let file_dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        file_dialog.SetOptions(file_dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        let filters = Filters::of(dialog);
        set_up(&file_dialog, dialog, &filters)?;
        // Windows adds this when people type a name without one.
        if let Some(extension) = dialog.all_extensions().first() {
            file_dialog.SetDefaultExtension(&HSTRING::from(*extension))?;
        }
        if let Some(name) = &dialog.file_name {
            file_dialog.SetFileName(&HSTRING::from(name.as_str()))?;
        }
        file_dialog.Show(None)?;
        Ok(path_of(&file_dialog.GetResult()?))
    }
}

/// The filters as Windows wants them: a name and "*.a;*.b" for each. The
/// strings are kept here, so the pointers in `specs` stay valid.
#[derive(Default)]
struct Filters {
    strings: Vec<(HSTRING, HSTRING)>,
}

impl Filters {
    fn of(dialog: &FileDialog) -> Filters {
        let strings = dialog
            .filters
            .iter()
            .map(|filter| {
                let pattern = filter
                    .extensions
                    .iter()
                    .map(|extension| format!("*.{extension}"))
                    .collect::<Vec<_>>()
                    .join(";");
                (HSTRING::from(filter.name.as_str()), HSTRING::from(pattern))
            })
            .collect();
        Filters { strings }
    }

    fn specs(&self) -> Vec<COMDLG_FILTERSPEC> {
        self.strings
            .iter()
            .map(|(name, pattern)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: PCWSTR(pattern.as_ptr()),
            })
            .collect()
    }
}

/// The title, file types and starting folder, the same for both dialogs.
///
/// # Safety
///
/// COM must be started on this thread, and `filters` must outlive the
/// dialog being shown.
unsafe fn set_up(
    file_dialog: &IFileDialog,
    dialog: &FileDialog,
    filters: &Filters,
) -> windows::core::Result<()> {
    // SAFETY: the caller started COM; every string passed lives until the
    // call returns, and the filter strings until the dialog is shown
    // (Windows copies them, but only once it opens).
    unsafe {
        if !dialog.title.is_empty() {
            file_dialog.SetTitle(&HSTRING::from(dialog.title.as_str()))?;
        }
        let specs = filters.specs();
        if !specs.is_empty() {
            file_dialog.SetFileTypes(&specs)?;
        }
        if let Some(directory) = &dialog.directory {
            let folder: windows::core::Result<IShellItem> = SHCreateItemFromParsingName(
                &HSTRING::from(directory.as_os_str()),
                None::<&IBindCtx>,
            );
            // A folder that is gone isn't a reason not to ask.
            if let Ok(folder) = folder {
                file_dialog.SetFolder(&folder)?;
            }
        }
    }
    Ok(())
}

/// Cancelling is an answer, not a failure; anything else is logged.
fn log_unless_cancelled(error: &windows::core::Error) {
    if error.code() != ERROR_CANCELLED.to_hresult() {
        tracing::warn!(%error, "the file dialog failed");
    }
}
