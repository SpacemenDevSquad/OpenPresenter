//! The JSON messages remotes send and get back over their WebSocket. Each
//! has a `type`: `{"type":"pair","password":"…","name":"…"}`.

use super::RemoteAction;
use serde::{Deserialize, Serialize};

/// What a remote sends. The first message must be `pair` or `hello`.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Request {
    /// A new device asks to pair, giving the password and its name.
    Pair {
        password: String,
        #[serde(default)]
        name: String,
    },
    /// A paired device signs in with its key.
    Hello {
        key: String,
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
            Request::Pair { .. } | Request::Hello { .. } => None,
        }
    }
}

/// What OpenPresenter answers.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Reply {
    /// Paired: sign in with `key` from now on.
    Paired { key: String },
    /// Signed in.
    Welcome,
    /// Not let in, or signed out. The connection closes after it.
    Refused { reason: Refusal },
}

/// Why a remote wasn't let in or was signed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refusal {
    RemoteOff,
    NewDevicesOff,
    NoPassword,
    WrongPassword,
    UnknownDevice,
    NotSignedIn,
}

#[cfg(test)]
#[path = "../../tests/unit/remote/messages.rs"]
mod tests;
