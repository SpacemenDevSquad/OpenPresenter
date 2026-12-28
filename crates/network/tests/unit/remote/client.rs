//! A remote for tests: makes the channel as the web remote does, then
//! sends and hears sealed JSON.

use crate::secure::Channel;
use crate::secure::joining::{self, join};
use std::time::Duration;
use tungstenite::Message;

pub(crate) type Socket = joining::Socket;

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
    let socket = joining::open("127.0.0.1", port, "/socket/remote").expect("connects");
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("sets a timeout");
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

impl Remote {
    /// Connects and makes the channel as the web remote does.
    pub(crate) fn connect(port: u16) -> Self {
        let mut socket = open_socket(port);
        let joined = join(&mut socket).unwrap_or_else(|failure| panic!("joins: {failure:?}"));
        Self {
            socket,
            channel: joined.channel,
            code: joined.code,
            identity: joined.identity,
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
