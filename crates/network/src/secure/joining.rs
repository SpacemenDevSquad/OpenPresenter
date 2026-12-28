//! The connecting side of making a channel, as the web remote does it in
//! its `ts/secure/`: a mirror joining another OpenPresenter (ADR-0024).
//! [`handshake`](super::handshake) is the other side.

use super::{Channel, from_hex, keys, to_hex};
use ring::agreement::{EphemeralPrivateKey, UnparsedPublicKey, X25519, agree_ephemeral};
use ring::rand::SystemRandom;
use ring::signature::{ED25519, UnparsedPublicKey as SigningKey};
use serde::Deserialize;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use tungstenite::{Message, WebSocket};

/// How long reaching the other computer, and each step of the handshake,
/// may take.
const JOIN_TIME: Duration = Duration::from_secs(10);

/// A WebSocket to another OpenPresenter.
pub(crate) type Socket = WebSocket<TcpStream>;

/// A channel made with another OpenPresenter.
pub(crate) struct Joined {
    pub(crate) channel: Channel,
    /// What both screens show while pairing.
    pub(crate) code: String,
    /// The other OpenPresenter's long-term public key: the same every time
    /// for the same one.
    pub(crate) identity: Vec<u8>,
}

/// Why no channel was made.
#[derive(Debug)]
pub(crate) enum JoinFailure {
    /// Nothing answered at that address and port, or the connection broke.
    Unreachable,
    /// Something answered, but not as OpenPresenter does.
    NotOpenPresenter,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FromServer {
    Hello {
        key: String,
        identity: String,
        signature: String,
    },
}

/// Opens a WebSocket to `path` on `host`'s `port`.
pub(crate) fn open(host: &str, port: u16, path: &str) -> Result<Socket, JoinFailure> {
    let address = (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut addresses| addresses.next())
        .ok_or(JoinFailure::Unreachable)?;
    let stream =
        TcpStream::connect_timeout(&address, JOIN_TIME).map_err(|_| JoinFailure::Unreachable)?;
    stream
        .set_read_timeout(Some(JOIN_TIME))
        .map_err(|_| JoinFailure::Unreachable)?;
    let url = format!("ws://{host}:{port}{path}");
    let (socket, _) =
        tungstenite::client::client(url, stream).map_err(|_| JoinFailure::NotOpenPresenter)?;
    Ok(socket)
}

/// Makes the channel over `socket`, checking the other side's signature.
pub(crate) fn join(socket: &mut Socket) -> Result<Joined, JoinFailure> {
    let private = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new())
        .map_err(|_| JoinFailure::Unreachable)?;
    let public = private
        .compute_public_key()
        .map_err(|_| JoinFailure::Unreachable)?
        .as_ref()
        .to_vec();
    let commitment = keys::commitment(&public);
    let hello = format!(
        r#"{{"type":"hello","commitment":"{}"}}"#,
        to_hex(&commitment)
    );
    send_text(socket, hello)?;
    let FromServer::Hello {
        key,
        identity,
        signature,
    } = match socket.read() {
        Ok(Message::Text(text)) => {
            serde_json::from_str(&text).map_err(|_| JoinFailure::NotOpenPresenter)?
        }
        Ok(_) => return Err(JoinFailure::NotOpenPresenter),
        Err(_) => return Err(JoinFailure::Unreachable),
    };
    let hex = |text: &str| from_hex(text).ok_or(JoinFailure::NotOpenPresenter);
    let (server_public, identity, signature) = (hex(&key)?, hex(&identity)?, hex(&signature)?);
    SigningKey::new(&ED25519, &identity)
        .verify(&keys::signed_part(&commitment, &server_public), &signature)
        .map_err(|_| JoinFailure::NotOpenPresenter)?;
    send_text(
        socket,
        format!(r#"{{"type":"key","key":"{}"}}"#, to_hex(&public)),
    )?;
    let transcript = keys::transcript(&public, &server_public, &identity);
    let session = agree_ephemeral(
        private,
        &UnparsedPublicKey::new(&X25519, &server_public),
        |shared| keys::derive(shared, &transcript),
    )
    .map_err(|_| JoinFailure::NotOpenPresenter)?;
    Ok(Joined {
        channel: Channel::new(&session.to_server, &session.to_client),
        code: session.code,
        identity,
    })
}

fn send_text(socket: &mut Socket, text: String) -> Result<(), JoinFailure> {
    socket
        .send(Message::text(text))
        .map_err(|_| JoinFailure::Unreachable)
}
