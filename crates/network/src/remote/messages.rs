//! The JSON messages remotes send and get back once their channel is made
//! (sealed, `secure`). Each has a `type`: `{"type":"sign_in","secret":"…"}`.

use super::RemoteAction;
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
    Next,
    Previous,
    Black,
    Clear,
}

impl Request {
    /// The action asked for, if this is one.
    pub(crate) fn action(&self) -> Option<RemoteAction> {
        match self {
            Request::Next => Some(RemoteAction::Next),
            Request::Previous => Some(RemoteAction::Previous),
            Request::Black => Some(RemoteAction::Black),
            Request::Clear => Some(RemoteAction::Clear),
            _ => None,
        }
    }
}

/// What OpenPresenter sends.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Reply {
    /// What a device may do here: sent first, and again when it changes,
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
    /// Signed in.
    SignedIn,
    /// Not let in, or signed out. Only a wrong password leaves the
    /// connection open, to try again; anything else closes it.
    Refused { reason: Refusal },
}

/// Why a remote wasn't let in or was signed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refusal {
    ControllerOff,
    NewDevicesOff,
    NoPassword,
    WrongPassword,
    UnknownDevice,
    NotSignedIn,
    /// OpenPresenter stopped this device's pairing.
    PairingStopped,
}

#[cfg(test)]
#[path = "../../tests/unit/remote/messages.rs"]
mod tests;
