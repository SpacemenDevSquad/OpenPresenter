//! What the tests beside it share.

use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder of the test's own.
pub(crate) fn test_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("op-logs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the test folder can be made");
    folder
}

pub(crate) fn touch(folder: &Path, name: &str, text: &str) {
    fs::write(folder.join(name), text).expect("the test file can be written");
}
