//! The arithmetic both ends of a remote's connection do alike: hashes of
//! what was exchanged, and the keys and pairing code drawn from the secret
//! they agreed on. The web remote does the same in its `ts/secure/`.

use ring::digest::{SHA256, digest};
use ring::hkdf::{HKDF_SHA256, KeyType, Salt};

/// Named in everything hashed or signed, so nothing from another protocol,
/// or another version of this one, can be passed off as part of it.
pub(crate) const PROTOCOL: &[u8] = b"OpenPresenter remote 1";

/// The keys for one connection, and the code both screens show while a
/// device pairs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SessionKeys {
    /// Seals what the device sends.
    pub(crate) to_server: [u8; 32],
    /// Seals what OpenPresenter sends.
    pub(crate) to_client: [u8; 32],
    /// Six digits. Someone in the middle would have agreed on a different
    /// secret with each end, so the two screens would differ.
    pub(crate) code: String,
}

/// What the device sends first: a hash of its public key, which it shows
/// only after OpenPresenter has answered. Someone in the middle then can't
/// try key after key until the two pairing codes match.
pub(crate) fn commitment(client_public: &[u8]) -> [u8; 32] {
    hash(&[client_public])
}

/// What OpenPresenter signs: the device's commitment and its own public
/// key for this connection.
pub(crate) fn signed_part(commitment: &[u8], server_public: &[u8]) -> Vec<u8> {
    [PROTOCOL, commitment, server_public].concat()
}

/// A hash of everything that decided the keys, so both ends draw them from
/// the same exchange.
pub(crate) fn transcript(client_public: &[u8], server_public: &[u8], identity: &[u8]) -> [u8; 32] {
    hash(&[PROTOCOL, client_public, server_public, identity])
}

/// The keys and code drawn from the secret both ends agreed on.
pub(crate) fn derive(shared_secret: &[u8], transcript: &[u8]) -> SessionKeys {
    let secret = Salt::new(HKDF_SHA256, transcript).extract(shared_secret);
    let expand = |info: &[u8], out: &mut [u8]| {
        secret
            .expand(&[info], Length(out.len()))
            .and_then(|okm| okm.fill(out))
            .expect("HKDF gives up to 8160 bytes; these are a few");
    };
    let mut to_server = [0; 32];
    let mut to_client = [0; 32];
    let mut code = [0; 4];
    expand(b"client to server", &mut to_server);
    expand(b"server to client", &mut to_client);
    expand(b"pairing code", &mut code);
    SessionKeys {
        to_server,
        to_client,
        code: format!("{:06}", u32::from_be_bytes(code) % 1_000_000),
    }
}

fn hash(parts: &[&[u8]]) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(digest(&SHA256, &parts.concat()).as_ref());
    out
}

/// How many bytes HKDF should give.
struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/remote/secure/keys.rs"]
mod tests;
