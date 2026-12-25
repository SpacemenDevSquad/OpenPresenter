//! The open playlist as Controllers get it (ADR-0023), so the web remote
//! can draw the live slide itself: offered as a list of named pieces with
//! their sizes, then each piece sent once, when the device asks for it.
//! Sent ahead, the service itself only needs the live slide's number.

use super::messages::{PlaylistItemReply, PlaylistReply, Reply};
use std::sync::Arc;

/// The name of the playlist's own data among its pieces.
pub(crate) const PLAYLIST_NAME: &str = "playlist";

/// The first byte of a sealed piece. Sealed JSON starts with `{`.
const PIECE_MARK: u8 = 0;

/// The open playlist, for remotes to draw its slides.
pub struct Playlist {
    /// Names this playlist and everything in it: a new one is a new id.
    pub id: String,
    /// The data fingerprint of the types it was encoded with: a device
    /// draws the slides only if its renderer has the same.
    pub fingerprint: String,
    /// The church's CCLI license number, for Song info boxes.
    pub ccli_license: Option<u32>,
    /// The playlist itself, for the remote's renderer.
    pub data: Arc<[u8]>,
    /// Its pictures, videos' posters and fonts.
    pub items: Vec<PlaylistItem>,
    /// Where the items' bytes are read from, when a device asks.
    pub source: Arc<dyn PlaylistSource>,
}

/// One of a playlist's pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    /// Its name: `image/…`, `poster/…` or `font/…` (ADR-0023).
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
}

/// Reads a playlist's pieces. Called on the server's threads, where it may
/// take a while.
pub trait PlaylistSource: Send + Sync {
    /// The bytes of the item named `name`, or `None` if it is gone.
    fn read(&self, name: &str) -> Option<Vec<u8>>;
}

/// What Controllers are told of `playlist`.
pub(crate) fn offer(playlist: Option<&Playlist>) -> Reply {
    Reply::Playlist {
        playlist: playlist.map(|playlist| PlaylistReply {
            id: playlist.id.clone(),
            fingerprint: playlist.fingerprint.clone(),
            ccli_license: playlist.ccli_license,
            size: playlist.data.len() as u64,
            items: playlist
                .items
                .iter()
                .map(|item| PlaylistItemReply {
                    name: item.name.clone(),
                    size: item.size,
                })
                .collect(),
        }),
    }
}

/// The piece of `playlist` named `name`, if it is one of its pieces.
pub(crate) async fn read(playlist: &Arc<Playlist>, name: &str) -> Option<Vec<u8>> {
    if name == PLAYLIST_NAME {
        return Some(playlist.data.to_vec());
    }
    // Only what it offers: not any picture in the library.
    if !playlist.items.iter().any(|item| item.name == name) {
        return None;
    }
    let (source, name) = (Arc::clone(&playlist.source), name.to_owned());
    tokio::task::spawn_blocking(move || source.read(&name))
        .await
        .ok()
        .flatten()
}

/// A piece as sent, before sealing: the mark, the name's length (two
/// bytes, big-endian), the name, then the bytes.
pub(crate) fn piece(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(name.len()).ok()?;
    let mut plain = Vec::with_capacity(3 + name.len() + bytes.len());
    plain.push(PIECE_MARK);
    plain.extend_from_slice(&length.to_be_bytes());
    plain.extend_from_slice(name.as_bytes());
    plain.extend_from_slice(bytes);
    Some(plain)
}

#[cfg(test)]
#[path = "../../tests/unit/remote/playlist.rs"]
mod tests;
