//! What the server tells the operator.

use crate::RemoteAction;
use crate::mirror::MirrorEvent;

/// Something that happened on the network. Events arrive on the server's
/// threads, in the order they happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A new device started pairing, or changed its name while pairing.
    /// Show its name and `code` until [`Event::PairingEnded`], so the code
    /// can be compared with the one on the device.
    Pairing {
        /// Tells this pairing from others at the same time.
        connection: u64,
        /// The name the device gave, cleaned up.
        name: String,
        /// Six digits, the same as on the device unless someone is in the
        /// middle.
        code: String,
    },
    /// The device paired, gave up or left.
    PairingEnded {
        /// As in [`Event::Pairing`].
        connection: u64,
    },
    /// A new device paired. Keep it, so it can sign in with `key` from now
    /// on.
    Paired {
        /// The name the device gave, cleaned up.
        name: String,
        /// The secret it was given.
        key: String,
    },
    /// A paired device changed its name. Devices choose their own.
    Renamed {
        /// Its secret.
        key: String,
        /// Its new name, cleaned up.
        name: String,
    },
    /// A paired device signed in.
    Connected {
        /// Its secret.
        key: String,
    },
    /// A signed-in device left, or was signed out.
    Disconnected {
        /// Its secret.
        key: String,
    },
    /// A signed-in device asked for something.
    Action {
        /// Its secret.
        key: String,
        /// What it asked for.
        action: RemoteAction,
    },
    /// Something happened with a mirror (ADR-0024).
    Mirror(MirrorEvent),
}
