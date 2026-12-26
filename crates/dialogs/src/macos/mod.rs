//! macOS: AppKit's alerts and open and save panels.
//!
//! Only APIs that macOS 10.15 has are used. File types are given as
//! extensions (`allowedFileTypes`), not as UniformTypeIdentifiers types,
//! whose framework only exists from macOS 11: linking it stopped the app
//! from starting on 10.15.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

pub(crate) mod alert;
pub(crate) mod panels;

use objc2_foundation::{NSString, NSURL};
use std::path::{Path, PathBuf};

/// A file URL for `path`.
fn url_of(path: &Path) -> objc2::rc::Retained<NSURL> {
    let path = NSString::from_str(&path.to_string_lossy());
    // SAFETY: `fileURLWithPath:` takes any string and only builds a URL
    // object; it touches no file.
    unsafe { NSURL::fileURLWithPath(&path) }
}

/// The path of a file URL.
fn path_of(url: &NSURL) -> Option<PathBuf> {
    // SAFETY: reading the `path` property of a URL the panel returned.
    let path = unsafe { url.path() }?;
    Some(PathBuf::from(path.to_string()))
}
