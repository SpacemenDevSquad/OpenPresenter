//! What the server tells the operator.

use crate::RemoteAction;

/// Something that happened on the network. Events arrive on the server's
/// threads, in the order they happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A new device paired with the password. Keep it, so it can sign in
    /// with `key` from now on.
    Paired {
        /// The name the device gave, cleaned up.
        name: String,
        /// The key it was given.
        key: String,
    },
    /// A paired device signed in.
    Connected {
        /// Its key.
        key: String,
    },
    /// A signed-in device left, or was signed out.
    Disconnected {
        /// Its key.
        key: String,
    },
    /// A signed-in device asked for something.
    Action {
        /// Its key.
        key: String,
        /// What it asked for.
        action: RemoteAction,
    },
}
