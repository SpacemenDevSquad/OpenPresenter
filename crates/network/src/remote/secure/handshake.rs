//! OpenPresenter's side of making a connection's channel. Three JSON text
//! messages, then only sealed binary ones:
//!
//! 1. The device: `{"type":"hello","commitment":…}`, a hash of its public
//!    key for this connection.
//! 2. OpenPresenter: `{"type":"hello","key":…,"identity":…,"signature":…}`,
//!    its own public key for this connection, its long-term public key,
//!    and its signature over the commitment and that key.
//! 3. The device: `{"type":"key","key":…}`, the public key it committed to.
//!
//! Everything is hex. Both then agree on a secret (X25519) and draw the
//! keys from it ([`keys::derive`]).

use super::identity::Identity;
use super::keys::{self, SessionKeys};
use super::{Channel, from_hex, to_hex};
use axum::extract::ws::{Message, WebSocket};
use ring::agreement::{EphemeralPrivateKey, UnparsedPublicKey, X25519, agree_ephemeral};
use ring::rand::SystemRandom;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::timeout;

/// How long the device has for its part of the handshake.
const HANDSHAKE_TIME: Duration = Duration::from_secs(10);

/// A connection with its channel made.
pub(crate) struct Secured {
    pub(crate) channel: Channel,
    /// What both screens show while the device pairs.
    pub(crate) code: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FromDevice {
    Hello { commitment: String },
    Key { key: String },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FromServer {
    Hello {
        key: String,
        identity: String,
        signature: String,
    },
}

/// Makes the channel with the device on `socket`. `None` if it didn't
/// follow the handshake in time, and the connection should close.
pub(crate) async fn handshake(socket: &mut WebSocket, identity: &Identity) -> Option<Secured> {
    let commitment = match receive(socket).await? {
        FromDevice::Hello { commitment } => {
            from_hex(&commitment).filter(|hash| hash.len() == 32)?
        }
        FromDevice::Key { .. } => return None,
    };
    let private = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new()).ok()?;
    let server_public = private.compute_public_key().ok()?;
    let server_public = server_public.as_ref();
    let hello = FromServer::Hello {
        key: to_hex(server_public),
        identity: to_hex(identity.public_key()),
        signature: to_hex(&identity.sign(&keys::signed_part(&commitment, server_public))),
    };
    let text = serde_json::to_string(&hello).ok()?;
    socket.send(Message::Text(text.into())).await.ok()?;
    let client_public = match receive(socket).await? {
        FromDevice::Key { key } => from_hex(&key)?,
        FromDevice::Hello { .. } => return None,
    };
    if keys::commitment(&client_public)[..] != commitment[..] {
        return None;
    }
    let transcript = keys::transcript(&client_public, server_public, identity.public_key());
    let session: SessionKeys = agree_ephemeral(
        private,
        &UnparsedPublicKey::new(&X25519, &client_public),
        |shared| keys::derive(shared, &transcript),
    )
    .ok()?;
    Some(Secured {
        channel: Channel::new(&session.to_client, &session.to_server),
        code: session.code,
    })
}

async fn receive(socket: &mut WebSocket) -> Option<FromDevice> {
    match timeout(HANDSHAKE_TIME, socket.recv()).await {
        Ok(Some(Ok(Message::Text(text)))) => serde_json::from_str(&text).ok(),
        _ => None,
    }
}
