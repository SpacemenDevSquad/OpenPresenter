//! Systems without PowerPoint.

use crate::PptxError;
use crate::convert::temp_folder::TempFolder;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub(super) fn installed() -> bool {
    false
}

pub(super) fn to_pdf(
    _path: &Path,
    _folder: &TempFolder,
    _cancel: &AtomicBool,
) -> Result<Vec<u8>, PptxError> {
    Err(PptxError::NoConverter)
}
