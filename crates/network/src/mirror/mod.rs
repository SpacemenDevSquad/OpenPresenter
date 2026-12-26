//! Mirrors (ADR-0024): another OpenPresenter editing this one's playlist.
//! A mirror connects to the master's server on the same port as remotes,
//! makes the same encrypted channel, pairs once (with the Mirroring
//! password, if required) and then signs in with its secret. After that
//! both sides only pass bytes, which the operators make sense of.
//!
//! [`serving`] is the master's side of one connection, [`client`] the
//! mirror's.

pub(crate) mod client;
mod messages;
pub(crate) mod serving;

use model::DATA_FINGERPRINT;

/// Where mirrors open their WebSocket.
pub(crate) const MIRROR_SOCKET: &str = "/socket/mirror";

/// The largest message either side sends: a piece of a picture or video,
/// which the operator sends in pieces smaller than this.
pub(crate) const LARGEST_MESSAGE: usize = 32 * 1024 * 1024;

/// The version this build reports, as the operator's (ADR-0017).
const VERSION: &str = match option_env!("OPENPRESENTER_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// What tells builds apart: only the same one may mirror, as both read
/// each other's playlist with `postcard`, which stores no field names.
pub(crate) fn this_build() -> String {
    format!("{VERSION} {DATA_FINGERPRINT}")
}

/// What the master's server tells its operator about mirrors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirrorEvent {
    /// A new mirror started pairing. Show its name and `code` until
    /// [`MirrorEvent::PairingEnded`].
    Pairing {
        /// Tells this pairing from others at the same time.
        connection: u64,
        /// The name it gave, cleaned up.
        name: String,
        /// Six digits, the same as on the mirror unless someone is in the
        /// middle.
        code: String,
    },
    /// The mirror paired, gave up or left.
    PairingEnded {
        /// As in [`MirrorEvent::Pairing`].
        connection: u64,
    },
    /// A new mirror paired. Keep it, so it can sign in with `key`.
    Paired {
        /// The name it gave, cleaned up.
        name: String,
        /// The secret it was given.
        key: String,
    },
    /// A paired mirror signed in on `connection`: send it the playlist.
    SignedIn {
        /// Where to send it things.
        connection: u64,
        /// Its secret.
        key: String,
        /// The name of the person at it, cleaned up.
        name: String,
    },
    /// A signed-in mirror left, or was signed out.
    Left {
        /// As in [`MirrorEvent::SignedIn`].
        connection: u64,
    },
    /// A signed-in mirror sent something.
    Data {
        /// As in [`MirrorEvent::SignedIn`].
        connection: u64,
        /// What it sent.
        bytes: Vec<u8>,
    },
}
