//! # HTTPS
//!
//! The one way OpenPresenter fetches from the internet: updates, Bible
//! translations and the Web Remote.
//!
//! ## Limits
//!
//! - HTTPS only. Trusts what this computer trusts, so it also works behind
//!   a church's or school's filtering proxy.
//! - Says only that it is OpenPresenter: no version, user or computer.
//! - Never called at startup; each caller runs it off the window thread.

use std::time::Duration;

/// How long connecting may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// How long to wait for more data before giving up.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// A client for OpenPresenter's requests. `whole` limits a whole request;
/// without it a slow download carries on while data keeps arriving.
pub fn agent(whole: Option<Duration>) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(whole)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .user_agent("OpenPresenter")
        .https_only(true)
        .build()
        .into()
}

/// Reading a response's body, up to a limit.
pub trait ReadUpTo {
    /// The body, refused if it is longer than `limit` bytes rather than
    /// read into memory.
    fn read_up_to(self, limit: u64) -> Result<Vec<u8>, ureq::Error>;
}

impl ReadUpTo for ureq::http::Response<ureq::Body> {
    fn read_up_to(mut self, limit: u64) -> Result<Vec<u8>, ureq::Error> {
        self.body_mut().with_config().limit(limit).read_to_vec()
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
