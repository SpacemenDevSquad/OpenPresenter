//! Where translations come from: the Free Use Bible API.

/// The API's address; every file is under it.
pub(crate) const API: &str = "https://bible.helloao.org/api";

/// The list of translations is about 1.3 MB; anything far bigger is
/// refused rather than read into memory.
pub(crate) const MAX_CATALOG_BYTES: u64 = 16 * 1024 * 1024;

/// A whole translation is about 8 MB; the same.
pub(crate) const MAX_TRANSLATION_BYTES: u64 = 64 * 1024 * 1024;

/// A network error, in words.
pub(crate) fn network(error: ureq::Error) -> crate::ScriptureError {
    crate::ScriptureError::Network(error.to_string())
}
