//! Remotes: devices that make an encrypted channel, pair once as a
//! Controller (with a password, if one is required), sign in with the
//! secret they were given, and then ask for the next or previous slide,
//! black or clear.

pub(crate) mod connection;
mod messages;
pub(crate) mod pairing;
pub(crate) mod secure;

use std::collections::{HashMap, HashSet};

/// How remotes are allowed to connect, as set in Settings → Connections →
/// Remote Controller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteSettings {
    /// Devices may connect as Controllers. Turning it off signs every
    /// Controller out.
    pub allow_controller: bool,
    /// New devices may pair. Paired devices sign in either way.
    pub allow_new_devices: bool,
    /// New devices must give `password` to pair. With it required but none
    /// set, none can.
    pub require_password: bool,
    /// What a new device must give to pair, when required.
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

/// The settings and the paired devices' names, by their secrets. Shared by
/// every connection, which watches it to sign out when it no longer may
/// stay, and to tell its device what changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct RemoteState {
    pub(crate) settings: RemoteSettings,
    pub(crate) devices: HashMap<String, String>,
    /// Pairings OpenPresenter stopped, by connection, until they close.
    pub(crate) stopped_pairings: HashSet<u64>,
}
