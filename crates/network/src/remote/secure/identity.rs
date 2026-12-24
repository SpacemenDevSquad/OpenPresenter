//! OpenPresenter's long-term signing key: what lets a paired device tell it
//! is talking to the same OpenPresenter as before.

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::fmt;

/// Why a signing key couldn't be made or read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    /// The computer gave no random numbers to make one.
    #[error("couldn't make a signing key for remotes")]
    Random,
    /// What was saved isn't a signing key.
    #[error("the remotes' signing key is damaged")]
    Damaged,
}

/// OpenPresenter's Ed25519 key. Kept by the operator in its settings, and
/// made once, the first time networking starts.
pub struct Identity {
    pair: Ed25519KeyPair,
    /// The key as saved (PKCS #8).
    saved: Vec<u8>,
}

impl Identity {
    /// A new, random key.
    pub fn generate() -> Result<Self, IdentityError> {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| IdentityError::Random)?;
        Self::from_pkcs8(document.as_ref())
    }

    /// The key saved earlier as [`Identity::to_text`] gave it.
    pub fn from_text(text: &str) -> Result<Self, IdentityError> {
        let bytes = super::from_hex(text.trim()).ok_or(IdentityError::Damaged)?;
        Self::from_pkcs8(&bytes)
    }

    fn from_pkcs8(bytes: &[u8]) -> Result<Self, IdentityError> {
        let pair = Ed25519KeyPair::from_pkcs8(bytes).map_err(|_| IdentityError::Damaged)?;
        Ok(Self {
            pair,
            saved: bytes.to_vec(),
        })
    }

    /// The key as text to save (hex). It is private: whoever has it can
    /// pass for this OpenPresenter.
    pub fn to_text(&self) -> String {
        super::to_hex(&self.saved)
    }

    /// The public half, which devices remember.
    pub(crate) fn public_key(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// Signs `message`.
    pub(crate) fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.pair.sign(message).as_ref().to_vec()
    }
}

/// Shows only the public half.
impl fmt::Debug for Identity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Identity")
            .field("public_key", &super::to_hex(self.public_key()))
            .finish()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/remote/secure/identity.rs"]
mod tests;
