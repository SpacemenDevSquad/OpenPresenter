//! Remotes: devices that pair with a password, sign in with a key, and
//! then ask for the next or previous slide, black or clear.

pub(crate) mod connection;
mod messages;
pub(crate) mod pairing;

use std::collections::HashSet;

/// How remotes are allowed to connect, as set in Settings → Connections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteSettings {
    /// Remotes may connect at all. Turning it off signs every device out.
    pub enabled: bool,
    /// New devices may pair. Paired devices sign in either way.
    pub allow_new_devices: bool,
    /// What a new device must give to pair. With none set, none can.
    pub password: String,
}

/// What a remote asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteAction {
    /// The next slide.
    Next,
    /// The previous slide.
    Previous,
    /// Black out the screens.
    Black,
    /// Bring the screens back from black.
    Clear,
}

/// The settings with the keys of the devices allowed to sign in. Shared by
/// every connection, which watches it to sign out when it no longer may
/// stay.
#[derive(Debug, Clone, Default)]
pub(crate) struct RemoteState {
    pub(crate) settings: RemoteSettings,
    pub(crate) keys: HashSet<String>,
}
