//! Looking for a newer version.

use crate::error::UpdateError;
use crate::source::{
    MANIFEST_URL, PRE_RELEASE_MANIFEST_URL, PUBLIC_KEY, TIMEOUT, fetch, public_key,
};
use crate::version::Version;
use serde::Deserialize;
use std::collections::BTreeMap;

/// What `latest.json` says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    /// The newest version, like `1.2.0` or `1.3.0-beta.1`.
    pub version: String,
    /// A web page about it.
    pub notes: String,
    /// Its download for each system, by [`platform`] name.
    pub downloads: BTreeMap<String, Download>,
}

/// One system's download.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Download {
    /// Where it is (https).
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
    /// The developer's minisign signature of the file (the whole
    /// `.minisig` text).
    pub signature: String,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// This is the newest version.
    UpToDate,
    /// A newer version is out.
    Available {
        /// Its version.
        version: String,
        /// A web page about it.
        notes: String,
        /// Its download for this system, if there is one.
        download: Option<Download>,
    },
}

/// This system's name in the manifest: `macos-aarch64`, `macos-x86_64`,
/// `windows-x86_64`, `linux-x86_64` and so on.
pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Asks openpresenter.org whether a version newer than `current` (this
/// build's version) is out; a pre-release counts only with `pre_releases`.
/// Blocking: up to 20 seconds.
pub fn check(current: &str, pre_releases: bool) -> Result<Check, UpdateError> {
    let key = public_key(PUBLIC_KEY)?;
    let agent = https::agent(Some(TIMEOUT));
    let address = if pre_releases {
        PRE_RELEASE_MANIFEST_URL
    } else {
        MANIFEST_URL
    };
    let Some(manifest) = fetch(&agent, address)? else {
        // Nothing is published yet, such as before the first full version.
        return Ok(Check::UpToDate);
    };
    let signature = fetch(&agent, &format!("{address}.minisig"))?
        .ok_or_else(|| UpdateError::Damaged("the signature is missing".into()))?;
    let signature = String::from_utf8(signature)
        .map_err(|_| UpdateError::Damaged("the signature isn't text".into()))?;
    let manifest = read_signed(&manifest, &signature, &key)?;
    compare(current, manifest, pre_releases)
}

/// Checks the manifest's signature, then reads it.
fn read_signed(
    manifest: &[u8],
    signature: &str,
    key: &minisign_verify::PublicKey,
) -> Result<Manifest, UpdateError> {
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
    key.verify(manifest, &signature, false)
        .map_err(|_| UpdateError::BadSignature)?;
    serde_json::from_slice(manifest).map_err(|error| UpdateError::Damaged(error.to_string()))
}

/// Whether the manifest's version is one to offer to `current`.
fn compare(current: &str, manifest: Manifest, pre_releases: bool) -> Result<Check, UpdateError> {
    let newest = Version::parse(&manifest.version)
        .ok_or_else(|| UpdateError::Damaged(format!("version {}", manifest.version)))?;
    let current = Version::parse(current)
        .ok_or_else(|| UpdateError::Damaged(format!("this build's version {current}")))?;
    // Decided here too, not only by which address was asked: whatever the
    // website answers, a pre-release is never offered unasked.
    if newest <= current || (newest.is_pre_release() && !pre_releases) {
        return Ok(Check::UpToDate);
    }
    let download = manifest.downloads.get(&platform()).cloned();
    Ok(Check::Available {
        version: manifest.version,
        notes: manifest.notes,
        download,
    })
}

#[cfg(test)]
#[path = "../tests/unit/checking.rs"]
mod tests;
