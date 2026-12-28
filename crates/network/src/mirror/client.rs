//! The mirror's side: connecting to a master, pairing or signing in, then
//! passing bytes both ways, on a thread of its own until it ends.

use super::messages::{Reply, Request};
use super::{LARGEST_MESSAGE, MIRROR_SOCKET, this_build};
use crate::pairing::Refusal;
use crate::secure::joining::{JoinFailure, Socket, join, open};
use crate::secure::{Channel, from_hex, to_hex};
use std::io::ErrorKind;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;
use tungstenite::Message;
use tungstenite::protocol::WebSocketConfig;

/// How long the thread waits for the master before looking for things to
/// send. Short, so typing reaches the master at once.
const POLL_TIME: Duration = Duration::from_millis(20);

/// The master to connect to, and what the mirror remembers of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Master {
    /// Its address, as typed: a name or an IP address.
    pub host: String,
    /// Its port (Networking's).
    pub port: u16,
    /// Its public key as hex, once paired: another OpenPresenter at the
    /// same address is refused.
    pub identity: Option<String>,
    /// The secret it gave when this mirror paired.
    pub secret: Option<String>,
}

/// What happened with the master. Arrives on the client's thread, in
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirrorUpdate {
    /// What the master allows; sent until signed in.
    Options {
        /// Mirroring is on there.
        allowed: bool,
        /// New mirrors may pair.
        new_devices: bool,
        /// Pairing needs the password.
        password: bool,
    },
    /// Pairing: show `code` to compare with the master's, and ask for the
    /// password if needed; then [`MirrorClient::pair`].
    Pairing {
        /// Six digits.
        code: String,
    },
    /// Paired: remember the master's `identity` and the `secret`, to sign
    /// in next time.
    Paired {
        /// The master's public key, as hex.
        identity: String,
        /// The mirror's secret.
        secret: String,
    },
    /// Signed in: the master's playlist follows.
    SignedIn,
    /// Not let in. Only [`Refusal::WrongPassword`] leaves the connection
    /// open, to try again.
    Refused(Refusal),
    /// Something from the master's operator.
    Data(Vec<u8>),
    /// The connection ended; nothing more comes.
    Ended(MirrorEnd),
}

/// Why the connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorEnd {
    /// Nothing answered, or the connection broke.
    Unreachable,
    /// Something answered, but not as OpenPresenter does.
    NotOpenPresenter,
    /// Another OpenPresenter answered than the one paired with.
    DifferentOpenPresenter,
    /// Either side closed it.
    Closed,
}

enum Outgoing {
    Pair(String),
    Data(Vec<u8>),
    Close,
}

/// A connection to a master. Dropping it disconnects.
pub struct MirrorClient {
    outbox: Sender<Outgoing>,
}

impl MirrorClient {
    /// Connects to `master` as `name`, on a thread of its own. `updates` is
    /// called on that thread as things happen, ending with
    /// [`MirrorUpdate::Ended`].
    pub fn connect(
        master: Master,
        name: String,
        updates: impl Fn(MirrorUpdate) + Send + 'static,
    ) -> Result<Self, std::io::Error> {
        let (outbox, inbox) = mpsc::channel();
        std::thread::Builder::new()
            .name("mirror".into())
            .spawn(move || {
                let end = run(&master, &name, &inbox, &updates);
                updates(MirrorUpdate::Ended(end));
            })?;
        Ok(Self { outbox })
    }

    /// Pairs with the password typed (empty when none is needed).
    pub fn pair(&self, password: &str) {
        let _ = self.outbox.send(Outgoing::Pair(password.to_owned()));
    }

    /// Sends `bytes` to the master's operator.
    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.outbox.send(Outgoing::Data(bytes));
    }

    /// Closes the connection.
    pub fn disconnect(&self) {
        let _ = self.outbox.send(Outgoing::Close);
    }
}

impl Drop for MirrorClient {
    fn drop(&mut self) {
        self.disconnect();
    }
}

struct Connection<'a> {
    socket: Socket,
    channel: Channel,
    name: &'a str,
}

fn run(
    master: &Master,
    name: &str,
    inbox: &Receiver<Outgoing>,
    updates: &impl Fn(MirrorUpdate),
) -> MirrorEnd {
    let failed = |failure| match failure {
        JoinFailure::Unreachable => MirrorEnd::Unreachable,
        JoinFailure::NotOpenPresenter => MirrorEnd::NotOpenPresenter,
    };
    let mut socket = match open(&master.host, master.port, MIRROR_SOCKET) {
        Ok(socket) => socket,
        Err(failure) => return failed(failure),
    };
    let joined = match join(&mut socket) {
        Ok(joined) => joined,
        Err(failure) => return failed(failure),
    };
    let identity = to_hex(&joined.identity);
    if master
        .identity
        .as_ref()
        .is_some_and(|known| from_hex(known).as_deref() != Some(&joined.identity[..]))
    {
        return MirrorEnd::DifferentOpenPresenter;
    }
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(LARGEST_MESSAGE);
    config.max_frame_size = Some(LARGEST_MESSAGE);
    socket.set_config(|current| *current = config);
    if socket.get_ref().set_read_timeout(Some(POLL_TIME)).is_err() {
        return MirrorEnd::Unreachable;
    }
    let mut connection = Connection {
        socket,
        channel: joined.channel,
        name,
    };
    let first = match &master.secret {
        Some(secret) => Request::SignIn {
            secret: secret.clone(),
            name: name.to_owned(),
            build: this_build(),
        },
        None => {
            updates(MirrorUpdate::Pairing { code: joined.code });
            Request::Pairing {
                name: name.to_owned(),
                build: this_build(),
            }
        }
    };
    if connection.send(&first).is_err() {
        return MirrorEnd::Unreachable;
    }
    connection.serve(&identity, inbox, updates)
}

impl Connection<'_> {
    /// Passes messages both ways until the connection ends.
    fn serve(
        &mut self,
        identity: &str,
        inbox: &Receiver<Outgoing>,
        updates: &impl Fn(MirrorUpdate),
    ) -> MirrorEnd {
        loop {
            match self.socket.read() {
                Ok(Message::Binary(sealed)) => {
                    let Some(reply) = self
                        .channel
                        .open(&sealed)
                        .and_then(|plain| postcard::from_bytes::<Reply>(&plain).ok())
                    else {
                        return MirrorEnd::NotOpenPresenter;
                    };
                    if let Some(end) = self.heard(reply, identity, updates) {
                        return end;
                    }
                }
                Ok(Message::Close(_)) => return MirrorEnd::Closed,
                Ok(_) => {}
                Err(tungstenite::Error::Io(error))
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return MirrorEnd::Unreachable,
            }
            loop {
                let request = match inbox.try_recv() {
                    Ok(Outgoing::Pair(password)) => Request::Pair {
                        name: self.name.to_owned(),
                        password,
                    },
                    Ok(Outgoing::Data(bytes)) => Request::Data(bytes),
                    Ok(Outgoing::Close) | Err(TryRecvError::Disconnected) => {
                        let _ = self.socket.close(None);
                        let _ = self.socket.flush();
                        return MirrorEnd::Closed;
                    }
                    Err(TryRecvError::Empty) => break,
                };
                if self.send(&request).is_err() {
                    return MirrorEnd::Unreachable;
                }
            }
        }
    }

    /// Passes on what the master said; `Some` when it ends the connection.
    fn heard(
        &mut self,
        reply: Reply,
        identity: &str,
        updates: &impl Fn(MirrorUpdate),
    ) -> Option<MirrorEnd> {
        let update = match reply {
            Reply::Options {
                allowed,
                new_devices,
                password,
            } => MirrorUpdate::Options {
                allowed,
                new_devices,
                password,
            },
            Reply::Paired { secret } => MirrorUpdate::Paired {
                identity: identity.to_owned(),
                secret,
            },
            Reply::SignedIn => MirrorUpdate::SignedIn,
            Reply::Refused(reason) => {
                updates(MirrorUpdate::Refused(reason));
                return (reason != Refusal::WrongPassword).then_some(MirrorEnd::Closed);
            }
            Reply::Data(bytes) => MirrorUpdate::Data(bytes),
        };
        updates(update);
        None
    }

    fn send(&mut self, request: &Request) -> Result<(), ()> {
        let plain = postcard::to_stdvec(request).map_err(|_| ())?;
        let sealed = self.channel.seal(&plain);
        self.socket.send(Message::binary(sealed)).map_err(|_| ())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/mirror/client.rs"]
mod tests;
