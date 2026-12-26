//! A remote for tests: makes the channel as the web remote does, then
//! sends and hears sealed JSON.

use crate::remote::secure::{Channel, from_hex, keys, to_hex};
use ring::agreement::{EphemeralPrivateKey, UnparsedPublicKey, X25519, agree_ephemeral};
use ring::rand::SystemRandom;
use ring::signature::{ED25519, UnparsedPublicKey as SigningKey};
use std::net::TcpStream;
use std::time::Duration;
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

pub(crate) type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

pub(crate) struct Remote {
    socket: Socket,
    channel: Channel,
    /// The pairing code it would show.
    pub(crate) code: String,
    /// OpenPresenter's public key, as it would remember it.
    pub(crate) identity: Vec<u8>,
}

/// A WebSocket to the server, giving up on reads after a few seconds.
pub(crate) fn open_socket(port: u16) -> Socket {
    let address = format!("ws://127.0.0.1:{port}/socket/remote");
    let (socket, _) = tungstenite::connect(address).expect("connects");
    if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("sets a timeout");
    }
    socket
}

/// Whether the server closes `socket` without saying anything more.
pub(crate) fn closes(socket: &mut Socket) -> bool {
    loop {
        match socket.read() {
            Ok(Message::Close(_)) | Err(_) => return true,
            Ok(Message::Ping(_) | Message::Pong(_)) => {}
            Ok(_) => return false,
        }
    }
}

fn hex(value: &serde_json::Value) -> Vec<u8> {
    from_hex(value.as_str().expect("hex text")).expect("hex")
}

impl Remote {
    pub(crate) fn connect(port: u16) -> Self {
        let mut socket = open_socket(port);
        let private = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new()).expect("a key");
        let public = private
            .compute_public_key()
            .expect("public")
            .as_ref()
            .to_vec();
        let commitment = keys::commitment(&public);
        let hello = format!(
            r#"{{"type":"hello","commitment":"{}"}}"#,
            to_hex(&commitment)
        );
        socket.send(Message::text(hello)).expect("sends");
        let answer: serde_json::Value = match socket.read().expect("hears") {
            Message::Text(text) => serde_json::from_str(&text).expect("json"),
            other => panic!("not the handshake: {other:?}"),
        };
        let server_public = hex(&answer["key"]);
        let identity = hex(&answer["identity"]);
        SigningKey::new(&ED25519, &identity)
            .verify(
                &keys::signed_part(&commitment, &server_public),
                &hex(&answer["signature"]),
            )
            .expect("signed by OpenPresenter");
        let key = format!(r#"{{"type":"key","key":"{}"}}"#, to_hex(&public));
        socket.send(Message::text(key)).expect("sends");
        let transcript = keys::transcript(&public, &server_public, &identity);
        let session = agree_ephemeral(
            private,
            &UnparsedPublicKey::new(&X25519, &server_public),
            |shared| keys::derive(shared, &transcript),
        )
        .expect("agrees");
        Self {
            socket,
            channel: Channel::new(&session.to_server, &session.to_client),
            code: session.code,
            identity,
        }
    }

    pub(crate) fn send(&mut self, json: &str) {
        let sealed = self.channel.seal(json.as_bytes());
        self.socket.send(Message::binary(sealed)).expect("sends");
    }

    pub(crate) fn hear(&mut self) -> serde_json::Value {
        serde_json::from_slice(&self.hear_plain()).expect("json")
    }

    /// The next sealed message, opened.
    fn hear_plain(&mut self) -> Vec<u8> {
        loop {
            match self.socket.read().expect("hears") {
                Message::Binary(sealed) => return self.channel.open(&sealed).expect("opens"),
                Message::Text(text) => panic!("unsealed: {text}"),
                _ => {}
            }
        }
    }

    /// The next playlist piece's name and bytes, or the JSON heard
    /// instead.
    pub(crate) fn hear_piece(&mut self) -> Result<(String, Vec<u8>), serde_json::Value> {
        let plain = self.hear_plain();
        if plain.first() != Some(&0) {
            return Err(serde_json::from_slice(&plain).expect("json"));
        }
        let length = usize::from(u16::from_be_bytes([plain[1], plain[2]]));
        let name = String::from_utf8(plain[3..3 + length].to_vec()).expect("a name");
        Ok((name, plain[3 + length..].to_vec()))
    }

    pub(crate) fn say(&mut self, json: &str) -> serde_json::Value {
        self.send(json);
        self.hear()
    }

    /// Connects and hears the theme and options first sent.
    pub(crate) fn with_options(port: u16) -> (Self, serde_json::Value) {
        let mut remote = Self::connect(port);
        assert_eq!(remote.hear()["type"], "theme");
        let options = remote.hear();
        assert_eq!(options["type"], "options");
        (remote, options)
    }

    /// Hears what a Controller is sent after signing in: the slide
    /// buttons, the live slide, macros, props, timers and the playlist.
    pub(crate) fn hear_controls(&mut self) -> [serde_json::Value; 6] {
        ["slides", "live", "macros", "props", "timers", "playlist"].map(|kind| {
            let message = self.hear();
            assert_eq!(message["type"], kind);
            message
        })
    }

    pub(crate) fn closes(&mut self) -> bool {
        closes(&mut self.socket)
    }
}
