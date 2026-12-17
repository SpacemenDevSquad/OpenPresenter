//! Where updates come from, and the key they are signed with.

use crate::error::UpdateError;
use std::time::Duration;

/// Where the newest version is described.
pub const MANIFEST_URL: &str = "https://openpresenter.org/updates/latest.json";

/// Where the manifest's signature is: the manifest's address plus
/// `.minisig`.
pub const SIGNATURE_URL: &str = "https://openpresenter.org/updates/latest.json.minisig";

/// The developer's minisign public key (key ID C0AD8E6244EA03E1; the
/// secret half stays with the developer, `packaging/README.md`). A build
/// with an empty one says updates aren't set up.
pub(crate) const PUBLIC_KEY: &str = include_str!("../update-key.pub");

/// The manifest and its signature are small; anything bigger is refused
/// rather than read into memory.
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// How long a check may take before it gives up.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) fn public_key(text: &str) -> Result<minisign_verify::PublicKey, UpdateError> {
    if text.trim().is_empty() {
        return Err(UpdateError::NotSetUp);
    }
    minisign_verify::PublicKey::decode(text.trim())
        .map_err(|_| UpdateError::Damaged("the built-in public key".into()))
}

/// An HTTPS client that trusts what this computer trusts (so it also works
/// behind a church's or school's filtering proxy) and says only that it is
/// OpenPresenter. `whole` limits a whole request; a download has none, but
/// gives up if no data arrives for 30 seconds.
pub(crate) fn agent(whole: Option<Duration>) -> ureq::Agent {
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

pub(crate) fn fetch(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, UpdateError> {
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

#[cfg(test)]
#[path = "../tests/unit/source.rs"]
mod tests;
