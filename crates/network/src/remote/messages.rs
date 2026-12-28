//! The JSON messages remotes send and get back once their channel is made
//! (sealed, `secure`). Each has a `type`: `{"type":"sign_in","secret":"…"}`.

use super::RemoteAction;
use super::controls::{LiveSlide, MacroButton, PropButton};
use crate::pairing::{PairingState, Refusal};
use serde::{Deserialize, Serialize};

/// What a remote sends.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Request {
    /// A paired device signs in as a Controller with its secret, and the
    /// name it now goes by.
    SignIn {
        secret: String,
        #[serde(default)]
        name: String,
    },
    /// A new device has started pairing: OpenPresenter shows its name and
    /// the pairing code until it pairs or leaves. Sent again whenever the
    /// name is changed on the device.
    Pairing {
        #[serde(default)]
        name: String,
    },
    /// A new device pairs as a Controller, giving its name and the password
    /// (empty when none is needed).
    Pair {
        #[serde(default)]
        name: String,
        #[serde(default)]
        password: String,
    },
    /// A signed-in device changed its name. Devices choose their own.
    Rename {
        #[serde(default)]
        name: String,
    },
    /// The next slide, if `from` is still live (safe to resend).
    Next {
        #[serde(flatten)]
        from: LiveSlide,
    },
    /// The previous slide, if `from` is still live (safe to resend).
    Previous {
        #[serde(flatten)]
        from: LiveSlide,
    },
    /// Slide `slide` of `playlist`, the offered playlist as the remote has
    /// it (safe to resend).
    GoTo {
        playlist: String,
        slide: usize,
    },
    /// Sends these pieces of the offered playlist, each as it is read.
    Fetch {
        names: Vec<String>,
    },
    /// Runs a pinned macro.
    RunMacro {
        id: i64,
    },
    /// Puts a prop on every display, or takes it off.
    Prop {
        id: i64,
        on: bool,
    },
    /// Starts or stops a timer.
    Timer {
        id: i64,
        running: bool,
    },
    ResetTimer {
        id: i64,
    },
}

impl Reply {
    /// What a device not yet signed in is told it may do.
    pub(crate) fn options(state: &PairingState) -> Self {
        let settings = &state.settings;
        Self::Options {
            controller: settings.allowed,
            new_devices: settings.allowed && settings.allow_new_devices,
            password: settings.require_password,
        }
    }
}

impl Request {
    /// The action asked for, if this is one.
    pub(crate) fn action(&self) -> Option<RemoteAction> {
        match self {
            Request::Next { from } => Some(RemoteAction::Next { from: from.clone() }),
            Request::Previous { from } => Some(RemoteAction::Previous { from: from.clone() }),
            Request::GoTo { playlist, slide } => Some(RemoteAction::GoTo {
                playlist: playlist.clone(),
                slide: *slide,
            }),
            Request::RunMacro { id } => Some(RemoteAction::RunMacro { id: *id }),
            Request::Prop { id, on } => Some(RemoteAction::SetProp { id: *id, on: *on }),
            Request::Timer { id, running } => Some(RemoteAction::SetTimer {
                id: *id,
                running: *running,
            }),
            Request::ResetTimer { id } => Some(RemoteAction::ResetTimer { id: *id }),
            _ => None,
        }
    }
}

/// What OpenPresenter sends.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Reply {
    /// OpenPresenter's UI theme: sent first, and again when it changes.
    Theme { name: String },
    /// What a device may do here: sent next, and again when it changes,
    /// until the device signs in.
    Options {
        /// Devices may connect as Controllers.
        controller: bool,
        /// New devices may pair.
        new_devices: bool,
        /// New devices need the password.
        password: bool,
    },
    /// Paired: sign in with `secret` from now on.
    Paired { secret: String },
    /// Signed in. What it controls follows.
    SignedIn,
    /// Which slide buttons do anything.
    Slides { previous: bool, next: bool },
    /// The live slide.
    Live {
        #[serde(flatten)]
        live: LiveSlide,
    },
    /// The open playlist's pieces, to fetch the missing ones; `null` when
    /// none is open or it has never been saved (`unsaved`).
    Playlist {
        playlist: Option<PlaylistReply>,
        unsaved: bool,
    },
    /// A piece asked for that can't be sent (the playlist changed, or it
    /// is gone).
    Missing { name: String },
    /// The pinned macros.
    Macros { macros: Vec<MacroButton> },
    /// The props. Their pictures come one by one, once each.
    Props { props: Vec<PropButton> },
    /// A prop's picture: a JPEG in base64.
    Picture { prop: i64, jpeg: String },
    /// The timers.
    Timers { timers: Vec<TimerReply> },
    /// Not let in, or signed out. Only a wrong password leaves the
    /// connection open, to try again; anything else closes it.
    Refused { reason: Refusal },
}

/// A timer as a Controller is told it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct TimerReply {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// Counting down now, from `left` when it arrives.
    pub(crate) running: bool,
    /// Milliseconds left (negative: overtime); none while it shows `until`.
    pub(crate) left: Option<i64>,
    /// The time of day it counts to ("10:30 AM"), before it starts.
    pub(crate) until: Option<String>,
    /// It goes on counting below zero instead of stopping there.
    pub(crate) keeps_counting: bool,
}

/// The open playlist as offered to Controllers.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct PlaylistReply {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) fingerprint: String,
    pub(crate) ccli_license: Option<u32>,
    /// The playlist's own size in bytes (the piece named `playlist`).
    pub(crate) size: u64,
    pub(crate) items: Vec<PlaylistItemReply>,
}

/// One of the open playlist's pieces.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct PlaylistItemReply {
    pub(crate) name: String,
    pub(crate) size: u64,
}

#[cfg(test)]
#[path = "../../tests/unit/remote/messages.rs"]
mod tests;
