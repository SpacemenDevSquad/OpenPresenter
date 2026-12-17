//! Files, and the file addresses ProPresenter writes.

use crate::error::ImportError;
use crate::proto;
use std::path::{Path, PathBuf};

/// True for a `.pro` file name (any capitalization).
pub fn is_song_file(path: &Path) -> bool {
    has_extension(path, "pro")
}

/// True for a `.proplaylist` file name (any capitalization).
pub fn is_playlist_file(path: &Path) -> bool {
    has_extension(path, "proplaylist")
}

/// The last part of a URL's path, decoded ("Amazing Grace.pro").
pub(crate) fn url_file_name(url: &proto::Url) -> Option<String> {
    let path = url_path(url)?;
    let name = path.rsplit('/').next()?.to_string();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn url_file_stem(url: &proto::Url) -> Option<String> {
    url_file_name(url).map(|name| file_stem(Path::new(&name)))
}

/// A `file://` URL (or a relative path) as a path on this computer.
pub(crate) fn url_to_path(url: &proto::Url) -> Option<PathBuf> {
    let path = url_path(url)?;
    // "/C:/Users/…" on Windows.
    let bytes = path.as_bytes();
    let path = if bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':' {
        &path[1..]
    } else {
        &path
    };
    Some(PathBuf::from(path))
}

/// The decoded path of a URL, with `/` separators.
fn url_path(url: &proto::Url) -> Option<String> {
    let raw = if url.absolute_string.is_empty() {
        &url.relative_path
    } else {
        &url.absolute_string
    };
    if raw.is_empty() {
        return None;
    }
    let without_scheme = raw.strip_prefix("file://").unwrap_or(raw);
    // "file://localhost/…".
    let without_host = without_scheme
        .strip_prefix("localhost")
        .unwrap_or(without_scheme);
    Some(percent_decode(without_host).replace('\\', "/"))
}

/// Decodes `%20`-style escapes (invalid ones are kept as they are).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |byte: u8| char::from(byte).to_digit(16);
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).copied().and_then(hex),
                bytes.get(index + 2).copied().and_then(hex),
            )
        {
            // Both digits are below 16, so this fits in a byte.
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, ImportError> {
    std::fs::read(path).map_err(|source| ImportError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn has_extension(path: &Path, wanted: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
}

#[cfg(test)]
#[path = "../tests/unit/paths.rs"]
mod tests;
