//! The remotes' encrypted channel (ADR-0023). The remote's pages arrive
//! over plain HTTP, so their WebSocket makes its own: both sides agree on
//! fresh keys for each connection (X25519), OpenPresenter signs its half
//! with its long-term key (Ed25519) so a device that paired can tell it is
//! the same OpenPresenter, and every message after that is sealed
//! (ChaCha20-Poly1305). Someone listening on the network sees neither the
//! password nor a device's secret.
//!
//! Limits: someone who can change traffic, not just read it, could also
//! change the page's own script on its way, which only HTTPS would stop.

mod channel;
mod handshake;
mod identity;
pub(crate) mod joining;
pub(crate) mod keys;

pub(crate) use channel::Channel;
pub(crate) use handshake::{Secured, handshake};
pub use identity::{Identity, IdentityError};

/// `bytes` as lowercase hex.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes written as hex in `text`, or `None` if it isn't hex.
pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|start| {
            text.get(start..start + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/secure/hex.rs"]
mod tests;
