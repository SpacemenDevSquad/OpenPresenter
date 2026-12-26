//! Choosing files or a folder to open, or where to save.

use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use crate::macos::panels as system;
#[cfg(target_os = "windows")]
use crate::win32::files as system;

/// One kind of file the dialog lets people pick, such as
/// "OpenPresenter playlist" with `opp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Filter {
    /// What people see.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub(crate) name: String,
    /// Extensions without the dot.
    pub(crate) extensions: Vec<String>,
}

/// A dialog to open or save files, set up step by step and then shown with
/// one of [`pick_file`](Self::pick_file), [`pick_files`](Self::pick_files),
/// [`pick_folder`](Self::pick_folder) or [`save_file`](Self::save_file).
/// Each returns `None` if it was cancelled.
#[derive(Debug, Clone, Default)]
pub struct FileDialog {
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) title: String,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) filters: Vec<Filter>,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) directory: Option<PathBuf>,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) file_name: Option<String>,
}

impl FileDialog {
    /// A dialog with no title, filters or starting folder.
    pub fn new() -> FileDialog {
        FileDialog::default()
    }

    /// The dialog's title.
    pub fn set_title(mut self, title: impl Into<String>) -> FileDialog {
        self.title = title.into();
        self
    }

    /// Lets people pick files with these extensions (without the dot).
    /// With no filter, any file can be picked.
    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[&str]) -> FileDialog {
        self.filters.push(Filter {
            name: name.into(),
            extensions: extensions
                .iter()
                .map(|extension| extension.to_string())
                .collect(),
        });
        self
    }

    /// The folder it opens in.
    pub fn set_directory(mut self, directory: impl AsRef<Path>) -> FileDialog {
        self.directory = Some(directory.as_ref().to_path_buf());
        self
    }

    /// The name it suggests when saving.
    pub fn set_file_name(mut self, file_name: impl Into<String>) -> FileDialog {
        self.file_name = Some(file_name.into());
        self
    }

    /// Every extension of every filter, once each, in order.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) fn all_extensions(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for extension in self.filters.iter().flat_map(|filter| &filter.extensions) {
            if !all
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
            {
                all.push(extension);
            }
        }
        all
    }

    /// Asks for one file to open.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn pick_file(self) -> Option<PathBuf> {
        system::open(&self, system::Pick::File).into_iter().next()
    }

    /// Asks for one or more files to open.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        let paths = system::open(&self, system::Pick::Files);
        (!paths.is_empty()).then_some(paths)
    }

    /// Asks for a folder.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn pick_folder(self) -> Option<PathBuf> {
        system::open(&self, system::Pick::Folder).into_iter().next()
    }

    /// Asks where to save a file. The extension of the first filter is
    /// added when people leave it out.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn save_file(self) -> Option<PathBuf> {
        system::save(&self)
    }
}

#[cfg(test)]
#[path = "../tests/unit/files.rs"]
mod tests;
