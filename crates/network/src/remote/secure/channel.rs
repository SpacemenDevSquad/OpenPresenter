//! Sealing and opening a connection's messages once the keys are agreed.

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};

/// One direction's key and how many messages it has sealed or opened.
struct Direction {
    key: LessSafeKey,
    count: u64,
}

impl Direction {
    fn new(key: &[u8; 32]) -> Self {
        let key = UnboundKey::new(&CHACHA20_POLY1305, key)
            .expect("a 32-byte key is what ChaCha20-Poly1305 takes");
        Self {
            key: LessSafeKey::new(key),
            count: 0,
        }
    }

    /// The next message's nonce: four zero bytes, then the count. Each
    /// direction has its own key, so both can count from zero.
    fn next_nonce(&mut self) -> Nonce {
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&self.count.to_be_bytes());
        self.count += 1;
        Nonce::assume_unique_for_key(nonce)
    }
}

/// Both directions of a connection. Messages must be opened in the order
/// they were sealed, which WebSockets keep, so one replayed, dropped or
/// reordered fails to open.
pub(crate) struct Channel {
    sealing: Direction,
    opening: Direction,
}

impl Channel {
    /// Seals with `sealing` and opens with `opening`.
    pub(crate) fn new(sealing: &[u8; 32], opening: &[u8; 32]) -> Self {
        Self {
            sealing: Direction::new(sealing),
            opening: Direction::new(opening),
        }
    }

    /// `plain`, sealed: the encrypted text and its 16-byte tag.
    pub(crate) fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        let nonce = self.sealing.next_nonce();
        let mut sealed = plain.to_vec();
        self.sealing
            .key
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut sealed)
            .expect("only fails past 256 GB in one message");
        sealed
    }

    /// What `sealed` says, or `None` if it was changed, replayed or sealed
    /// with another key.
    pub(crate) fn open(&mut self, sealed: &[u8]) -> Option<Vec<u8>> {
        let nonce = self.opening.next_nonce();
        let mut message = sealed.to_vec();
        let plain = self
            .opening
            .key
            .open_in_place(nonce, Aad::empty(), &mut message)
            .ok()?;
        Some(plain.to_vec())
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/remote/secure/channel.rs"]
mod tests;
