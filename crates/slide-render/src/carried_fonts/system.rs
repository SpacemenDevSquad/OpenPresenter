//! Fonts that come with the system and aren't carried in files (ADR-0002).

use std::path::Path;

/// Whether `file` came with macOS: Apple's license doesn't let it be passed
/// on, and every Mac has it.
#[cfg(target_os = "macos")]
pub(crate) fn came_with_system(file: &Path) -> bool {
    file.starts_with("/System/Library/")
}

/// Other systems don't keep their own fonts apart, so each font's
/// embedding bits decide.
#[cfg(not(target_os = "macos"))]
pub(crate) fn came_with_system(_file: &Path) -> bool {
    false
}
