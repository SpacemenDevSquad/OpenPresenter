//! Remotes: devices that make an encrypted channel, pair once as a
//! Controller (with a password, if one is required), sign in with the
//! secret they were given, and then move through slides, run pinned
//! macros, put props on and off, and start, stop and reset timers. They
//! are sent the open playlist ahead, to draw the live slide themselves.

pub(crate) mod connection;
pub(crate) mod controls;
mod messages;
pub(crate) mod pairing;
pub(crate) mod pictures;
pub(crate) mod playlist;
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

/// What a remote asks for. Each says what it wants, not what to toggle,
/// so it is safe to send twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteAction {
    /// The next slide (the first, if none is live), only if `from` is
    /// still live.
    Next {
        /// What the remote saw live.
        from: controls::LiveSlide,
    },
    /// The previous slide, only if `from` is still live.
    Previous {
        /// What the remote saw live.
        from: controls::LiveSlide,
    },
    /// Slide `slide` of `playlist`, counted in running order in the
    /// playlist as offered: only if that is still the open playlist,
    /// unchanged since.
    GoTo {
        /// The offered playlist's id.
        playlist: String,
        /// The slide's number in it.
        slide: usize,
    },
    /// Run the pinned macro `id`.
    RunMacro {
        /// The library's id for it.
        id: i64,
    },
    /// Put prop `id` on every display, or take it off.
    SetProp {
        /// The library's id for it.
        id: i64,
        /// On screen.
        on: bool,
    },
    /// Start or stop timer `id`.
    SetTimer {
        /// The library's id for it.
        id: i64,
        /// Counting.
        running: bool,
    },
    /// Reset timer `id`.
    ResetTimer {
        /// The library's id for it.
        id: i64,
    },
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
