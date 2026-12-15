//! # Updates
//!
//! Finds out whether a newer OpenPresenter is out (ADR-0018). Only when the
//! user has turned update checks on (or clicks Check Now): OpenPresenter
//! makes no network calls otherwise.
//!
//! A check fetches two small files from openpresenter.org, nothing else is
//! sent:
//!
//! - `latest.json` ([`Manifest`]): the newest version, a link to its notes,
//!   and for each system ([`platform`]) its download: address, size and
//!   minisign signature.
//! - `latest.json.minisig`: the developer's minisign signature of exactly
//!   those bytes.
//!
//! The signature is checked against the public key built into the app
//! (`update-key.pub` in this crate) before anything in the file is
//! believed, so a changed file, or one from anyone else, is refused even if
//! the website is taken over. A download is checked the same way, with its
//! own signature from the manifest ([`verify_download`]).
//!
//! Installing an update ([`download`], then [`install`]) downloads this
//! system's installer, checks its signature as it arrives, unpacks it next
//! to the installed app, and hands over to a small helper that replaces
//! the app once OpenPresenter has quit (ADR-0018).
//!
//! ## Boundaries
//!
//! - Blocking calls: run them off the UI thread. Never at startup, never on
//!   the output engine's side.
//! - No UI.

pub mod install;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the newest version is described.
pub const MANIFEST_URL: &str = "https://openpresenter.org/updates/latest.json";

/// Where the manifest's signature is: the manifest's address plus
/// `.minisig`.
pub const SIGNATURE_URL: &str = "https://openpresenter.org/updates/latest.json.minisig";

/// The developer's minisign public key (key ID C0AD8E6244EA03E1; the
/// secret half stays with the developer, `packaging/README.md`). A build
/// with an empty one says updates aren't set up.
const PUBLIC_KEY: &str = include_str!("../update-key.pub");

/// The manifest and its signature are small; anything bigger is refused
/// rather than read into memory.
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// How long a check may take before it gives up.
const TIMEOUT: Duration = Duration::from_secs(20);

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

/// Why a check or a download couldn't be trusted or finished.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// This build has no public key to check signatures with.
    #[error("updates aren't set up in this build")]
    NotSetUp,
    /// openpresenter.org couldn't be reached, or answered with an error.
    #[error("couldn't reach openpresenter.org: {0}")]
    Network(String),
    /// The signature doesn't match: the file was changed, or isn't the
    /// developer's.
    #[error("the update isn't signed by OpenPresenter's developer")]
    BadSignature,
    /// The file couldn't be understood.
    #[error("the update information is damaged: {0}")]
    Damaged(String),
    /// This copy of OpenPresenter wasn't installed from an installer (a
    /// developer build), so there is nothing to replace.
    #[error("only an installed OpenPresenter can update itself")]
    NotInstalled,
    /// Unpacking or installing the update failed.
    #[error("{0}")]
    Install(String),
}

/// This system's name in the manifest: `macos-aarch64`, `macos-x86_64`,
/// `windows-x86_64`, `linux-x86_64` and so on.
pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Asks openpresenter.org whether a version newer than `current` (this
/// build's version) is out. Blocking: up to 20 seconds.
pub fn check(current: &str) -> Result<Check, UpdateError> {
    let key = public_key(PUBLIC_KEY)?;
    let agent = agent(Some(TIMEOUT));
    let manifest = fetch(&agent, MANIFEST_URL)?;
    let signature = fetch(&agent, SIGNATURE_URL)?;
    let signature = String::from_utf8(signature)
        .map_err(|_| UpdateError::Damaged("the signature isn't text".into()))?;
    check_signed(current, &manifest, &signature, &key)
}

/// Reads `reader` (a downloaded file) to its end and checks it against the
/// developer's `signature` from the manifest.
pub fn verify_download(reader: impl Read, signature: &str) -> Result<(), UpdateError> {
    verify_stream(reader, signature, &public_key(PUBLIC_KEY)?)
}

fn public_key(text: &str) -> Result<minisign_verify::PublicKey, UpdateError> {
    if text.trim().is_empty() {
        return Err(UpdateError::NotSetUp);
    }
    minisign_verify::PublicKey::decode(text.trim())
        .map_err(|_| UpdateError::Damaged("the built-in public key".into()))
}

/// Whether `candidate` is a newer version than `current` (false if either
/// isn't a version).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

/// Where downloaded updates wait to be installed: OpenPresenter's cache
/// folder (`~/Library/Caches/OpenPresenter/Updates` on macOS,
/// `%LOCALAPPDATA%\OpenPresenter\Updates` on Windows,
/// `~/.cache/openpresenter/updates` elsewhere).
pub fn download_folder() -> Option<PathBuf> {
    let home = |name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(target_os = "macos") {
        home("HOME").map(|home| home.join("Library/Caches/OpenPresenter/Updates"))
    } else if cfg!(windows) {
        home("LOCALAPPDATA").map(|local| local.join("OpenPresenter").join("Updates"))
    } else {
        home("XDG_CACHE_HOME")
            .filter(|folder| folder.is_absolute())
            .or_else(|| home("HOME").map(|home| home.join(".cache")))
            .map(|cache| cache.join("openpresenter").join("updates"))
    }
}

/// Downloads `download` into `folder`, checking its signature as it
/// arrives; a file that doesn't match is deleted. `progress` hears the
/// bytes so far and the total. Blocking: as long as the download takes.
pub fn download(
    download: &Download,
    folder: &Path,
    progress: impl FnMut(u64, u64),
) -> Result<PathBuf, UpdateError> {
    download_with(
        download,
        folder,
        &public_key(PUBLIC_KEY)?,
        progress,
        |url| {
            let response = agent(None)
                .get(url)
                .call()
                .map_err(|error| UpdateError::Network(error.to_string()))?;
            Ok(Box::new(response.into_body().into_reader()))
        },
    )
}

/// [`download`], with the key and the way the file is fetched given (so
/// tests needn't use the network).
fn download_with(
    download: &Download,
    folder: &Path,
    key: &minisign_verify::PublicKey,
    mut progress: impl FnMut(u64, u64),
    fetch: impl FnOnce(&str) -> Result<Box<dyn Read>, UpdateError>,
) -> Result<PathBuf, UpdateError> {
    let signature = minisign_verify::Signature::decode(&download.signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|_| UpdateError::BadSignature)?;
    // The file's own name from its address, with nothing that could reach
    // outside the folder.
    let name: String = download
        .url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let name = if name.trim_matches('.').is_empty() {
        "update".to_string()
    } else {
        name
    };
    let failed = |error: std::io::Error| UpdateError::Install(error.to_string());
    std::fs::create_dir_all(folder).map_err(failed)?;
    let path = folder.join(&name);
    let partial = folder.join(format!("{name}.part"));
    let result = (|| {
        let mut reader = fetch(&download.url)?;
        let mut file = std::fs::File::create(&partial).map_err(failed)?;
        let mut buffer = vec![0u8; 256 * 1024];
        let mut received = 0u64;
        loop {
            let read = reader
                .read(&mut buffer)
                .map_err(|error| UpdateError::Network(error.to_string()))?;
            if read == 0 {
                break;
            }
            received += read as u64;
            if received > download.size {
                return Err(UpdateError::Damaged(
                    "the download is bigger than it should be".into(),
                ));
            }
            verifier.update(&buffer[..read]);
            file.write_all(&buffer[..read]).map_err(failed)?;
            progress(received, download.size);
        }
        if received != download.size {
            return Err(UpdateError::Network(
                "the download stopped before the end".into(),
            ));
        }
        verifier.finalize().map_err(|_| UpdateError::BadSignature)?;
        file.sync_all().map_err(failed)?;
        std::fs::rename(&partial, &path).map_err(failed)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    Ok(path)
}

/// An HTTPS client that trusts what this computer trusts (so it also works
/// behind a church's or school's filtering proxy) and says only that it is
/// OpenPresenter. `whole` limits a whole request; a download has none, but
/// gives up if no data arrives for 30 seconds.
fn agent(whole: Option<Duration>) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(whole)
        .timeout_connect(Some(TIMEOUT))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("OpenPresenter")
        .https_only(true)
        .build()
        .into()
}

fn fetch(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, UpdateError> {
    let network = |error: ureq::Error| UpdateError::Network(error.to_string());
    agent
        .get(url)
        .call()
        .map_err(network)?
        .body_mut()
        .with_config()
        .limit(MAX_MANIFEST_BYTES)
        .read_to_vec()
        .map_err(network)
}

/// Checks the manifest's signature, then reads it and compares versions.
fn check_signed(
    current: &str,
    manifest: &[u8],
    signature: &str,
    key: &minisign_verify::PublicKey,
) -> Result<Check, UpdateError> {
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
    key.verify(manifest, &signature, false)
        .map_err(|_| UpdateError::BadSignature)?;
    let manifest: Manifest = serde_json::from_slice(manifest)
        .map_err(|error| UpdateError::Damaged(error.to_string()))?;
    let newest = Version::parse(&manifest.version)
        .ok_or_else(|| UpdateError::Damaged(format!("version {}", manifest.version)))?;
    let current = Version::parse(current)
        .ok_or_else(|| UpdateError::Damaged(format!("this build's version {current}")))?;
    if newest <= current {
        return Ok(Check::UpToDate);
    }
    let download = manifest.downloads.get(&platform()).cloned();
    Ok(Check::Available {
        version: manifest.version,
        notes: manifest.notes,
        download,
    })
}

fn verify_stream(
    mut reader: impl Read,
    signature: &str,
    key: &minisign_verify::PublicKey,
) -> Result<(), UpdateError> {
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| UpdateError::Damaged(error.to_string()))?;
        if read == 0 {
            break;
        }
        verifier.update(&buffer[..read]);
    }
    verifier.finalize().map_err(|_| UpdateError::BadSignature)
}

/// A version like `1.2.3` or `1.3.0-beta.1`, ordered as semantic versioning
/// orders them: a pre-release comes before its release.
#[derive(Debug, PartialEq, Eq)]
struct Version {
    numbers: [u64; 3],
    pre: Vec<Identifier>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Identifier {
    // Numbers sort before words (declared first).
    Number(u64),
    Word(String),
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let (release, pre) = match text.trim().split_once('-') {
            Some((release, pre)) => (release, Some(pre)),
            None => (text.trim(), None),
        };
        let mut parts = release.split('.');
        let mut numbers = [0u64; 3];
        for number in &mut numbers {
            *number = parts.next()?.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre {
            Some(pre) => pre
                .split('.')
                .map(|part| {
                    if part.is_empty() {
                        None
                    } else {
                        Some(part.parse().map_or_else(
                            |_| Identifier::Word(part.to_string()),
                            Identifier::Number,
                        ))
                    }
                })
                .collect::<Option<Vec<_>>>()?,
            None => Vec::new(),
        };
        Some(Self { numbers, pre })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        self.numbers.cmp(&other.numbers).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // A release comes after its pre-releases.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &str = include_str!("../tests/fixtures/test-key.pub");
    const MANIFEST: &[u8] = include_bytes!("../tests/fixtures/latest.json");
    const SIGNATURE: &str = include_str!("../tests/fixtures/latest.json.minisig");
    const DOWNLOAD: &[u8] = include_bytes!("../tests/fixtures/download.bin");

    fn key() -> minisign_verify::PublicKey {
        public_key(TEST_KEY).expect("the test key reads")
    }

    fn version(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn versions_are_ordered_like_semantic_versions() {
        let ordered = [
            "0.12.0",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "1.0.1",
            "1.2.0",
            "10.0.0",
        ];
        for pair in ordered.windows(2) {
            assert!(
                version(pair[0]) < version(pair[1]),
                "{} < {}",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(version("1.2.0"), version(" 1.2.0 "));
        for bad in ["1.2", "1.2.3.4", "one.2.3", "1.2.3-", "1.2.3-beta..1", ""] {
            assert!(Version::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_signed_newer_version_is_offered_with_this_systems_download() {
        let check = check_signed("1.0.0", MANIFEST, SIGNATURE, &key()).expect("checks");
        let Check::Available {
            version,
            notes,
            download,
        } = check
        else {
            panic!("1.2.0 is newer than 1.0.0");
        };
        assert_eq!(version, "1.2.0");
        assert_eq!(notes, "https://openpresenter.org/releases/1.2.0");
        let expected = matches!(platform().as_str(), "macos-aarch64" | "windows-x86_64");
        assert_eq!(download.is_some(), expected, "on {}", platform());
    }

    #[test]
    fn the_same_or_an_older_version_is_up_to_date() {
        for current in ["1.2.0", "1.3.0-beta.1", "2.0.0"] {
            assert_eq!(
                check_signed(current, MANIFEST, SIGNATURE, &key()).expect("checks"),
                Check::UpToDate,
                "{current}"
            );
        }
    }

    #[test]
    fn a_changed_manifest_is_refused() {
        let mut changed = MANIFEST.to_vec();
        let at = changed
            .windows(5)
            .position(|window| window == b"1.2.0")
            .expect("has the version");
        changed[at..at + 5].copy_from_slice(b"9.9.9");
        assert!(matches!(
            check_signed("1.0.0", &changed, SIGNATURE, &key()),
            Err(UpdateError::BadSignature)
        ));
        assert!(matches!(
            check_signed("1.0.0", MANIFEST, "not a signature", &key()),
            Err(UpdateError::BadSignature)
        ));
    }

    #[test]
    fn another_key_is_refused() {
        // A real key in the right format, but not the one that signed.
        let other = "untrusted comment: another key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        let other = public_key(other).expect("reads");
        assert!(matches!(
            check_signed("1.0.0", MANIFEST, SIGNATURE, &other),
            Err(UpdateError::BadSignature)
        ));
    }

    #[test]
    fn downloads_are_checked_against_their_signature() {
        let manifest: Manifest = serde_json::from_slice(MANIFEST).expect("reads");
        let signature = &manifest.downloads["macos-aarch64"].signature;
        verify_stream(DOWNLOAD, signature, &key()).expect("the real file passes");
        let mut changed = DOWNLOAD.to_vec();
        changed[0] ^= 1;
        assert!(matches!(
            verify_stream(changed.as_slice(), signature, &key()),
            Err(UpdateError::BadSignature)
        ));
    }

    #[test]
    fn the_developers_built_in_key_reads() {
        public_key(PUBLIC_KEY).expect("crates/updates/update-key.pub is a minisign public key");
    }

    #[test]
    fn downloads_are_saved_only_when_their_signature_matches() {
        let folder = std::env::temp_dir().join(format!("op-update-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let manifest: Manifest = serde_json::from_slice(MANIFEST).expect("reads");
        let good = manifest.downloads["macos-aarch64"].clone();
        let mut heard = 0;
        let path = download_with(
            &good,
            &folder,
            &key(),
            |so_far, _| heard = so_far,
            |_| Ok(Box::new(DOWNLOAD)),
        )
        .expect("a signed download is kept");
        assert_eq!(std::fs::read(&path).expect("there"), DOWNLOAD);
        assert_eq!(heard, DOWNLOAD.len() as u64);
        assert_eq!(
            path.file_name().expect("named"),
            "OpenPresenter-1.2.0-macOS-AppleSilicon.dmg"
        );

        let mut changed = DOWNLOAD.to_vec();
        changed[3] ^= 1;
        let refused = download_with(
            &good,
            &folder,
            &key(),
            |_, _| {},
            |_| Ok(Box::new(std::io::Cursor::new(changed))),
        );
        assert!(matches!(refused, Err(UpdateError::BadSignature)));
        let short = download_with(
            &good,
            &folder,
            &key(),
            |_, _| {},
            |_| Ok(Box::new(&DOWNLOAD[..10])),
        );
        assert!(matches!(short, Err(UpdateError::Network(_))));
        let mut sneaky = good.clone();
        sneaky.url = "https://example.org/../../etc/passwd".into();
        let named = download_with(
            &sneaky,
            &folder,
            &key(),
            |_, _| {},
            |_| Ok(Box::new(DOWNLOAD)),
        )
        .expect("kept");
        assert_eq!(
            named.parent(),
            Some(folder.as_path()),
            "stays in the folder"
        );
        let parts = std::fs::read_dir(&folder)
            .expect("reads")
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
            .count();
        assert_eq!(parts, 0, "refused downloads leave nothing behind");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn newer_compares_versions() {
        assert!(is_newer("0.12.0-beta.2", "0.12.0-beta.1"));
        assert!(!is_newer("0.12.0-beta.1", "0.12.0-beta.1"));
        assert!(!is_newer("not a version", "1.0.0"));
    }

    #[test]
    fn a_build_without_a_key_says_so() {
        assert!(matches!(public_key("  \n"), Err(UpdateError::NotSetUp)));
    }
}
