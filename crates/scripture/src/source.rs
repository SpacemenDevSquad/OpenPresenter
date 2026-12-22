//! Where translations come from: the Free Use Bible API.

use std::time::Duration;

/// The API's address; every file is under it.
pub(crate) const API: &str = "https://bible.helloao.org/api";

/// The list of translations is about 1.3 MB; anything far bigger is
/// refused rather than read into memory.
pub(crate) const MAX_CATALOG_BYTES: u64 = 16 * 1024 * 1024;

/// A whole translation is about 8 MB; the same.
pub(crate) const MAX_TRANSLATION_BYTES: u64 = 64 * 1024 * 1024;

/// An HTTPS client that trusts what this computer trusts (so it also works
/// behind a church's filtering proxy) and says only that it is
/// OpenPresenter. It gives up if no data arrives for 30 seconds.
pub(crate) fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("OpenPresenter")
        .https_only(true)
        .build()
        .into()
}

/// A network error, in words.
pub(crate) fn network(error: ureq::Error) -> crate::ScriptureError {
    crate::ScriptureError::Network(error.to_string())
}
