//! The messages themselves, and how they are written as lines.

use crate::commands::Command;
use crate::events::{Event, OutputState};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Version of this protocol. Both sides must match exactly. Bump it on any
/// change to a message type (including `model` types sent inside them).
pub const PROTOCOL_VERSION: u32 = 3;

/// Messages from a client (the operator, later a remote) to the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Must be the first message on a connection.
    Hello {
        /// The client's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// Who is connecting, for logs (for example "operator").
        client: String,
    },
    /// Something to do. Only valid after a [`ServerMessage::Welcome`].
    Command(Command),
}

/// Messages from the output engine to clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Reply to [`ClientMessage::Hello`]: versions match, here's the state.
    Welcome {
        /// The output's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// Everything the client needs to show the current state.
        state: Box<OutputState>,
    },
    /// Reply to [`ClientMessage::Hello`]: versions differ. The connection
    /// closes after this.
    Rejected {
        /// Why, for showing to the user.
        reason: String,
        /// The output's [`PROTOCOL_VERSION`].
        server_version: u32,
    },
    /// Something changed. Sent to every client.
    Event(Event),
}

/// A message that couldn't be encoded or decoded.
#[derive(Debug, thiserror::Error)]
#[error("invalid protocol message: {0}")]
pub struct ProtocolError(#[from] serde_json::Error);

/// Encodes a message as one line of JSON, ending in `\n`. JSON escapes line
/// breaks inside strings, so a message never spans two lines.
pub fn encode_line<T: Serialize>(message: &T) -> Result<String, ProtocolError> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// Decodes one line of JSON (with or without its line break).
pub fn decode_line<T: DeserializeOwned>(line: &str) -> Result<T, ProtocolError> {
    Ok(serde_json::from_str(line.trim_end_matches(['\r', '\n']))?)
}

#[cfg(test)]
#[path = "../tests/unit/messages.rs"]
mod tests;
