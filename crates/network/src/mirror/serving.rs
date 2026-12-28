//! The master's side of one mirror's WebSocket: its channel, pairing or
//! signing in, then passing bytes both ways until it leaves or may no
//! longer stay.

use super::messages::{Reply, Request};
use super::{MirrorEvent, this_build};
use crate::Event;
use crate::pairing::{
    PairingState, Refusal, clean_name, may_pair, may_start_pairing, may_stay, new_secret,
};
use crate::secure::{Channel, Secured, handshake};
use crate::server::Shared;
use axum::extract::ws::{Message, WebSocket};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::time::sleep;

/// How long a wrong password waits before it is refused.
const WRONG_PASSWORD_WAIT: Duration = Duration::from_secs(1);
/// Wrong passwords one connection may give before it is closed.
const WRONG_PASSWORDS_ALLOWED: u32 = 5;

/// Serves one mirror until it leaves.
pub(crate) async fn serve(mut socket: WebSocket, shared: Arc<Shared>) {
    let Some(Secured { channel, code }) = handshake(&mut socket, &shared.identity).await else {
        return;
    };
    let (outbox, inbox) = mpsc::unbounded_channel();
    let mut session = Session {
        connection: shared.next_connection.fetch_add(1, Ordering::Relaxed),
        socket,
        channel,
        shared,
        code,
        pairing: false,
        wrong_passwords: 0,
        secret: None,
        options: None,
        outbox,
    };
    let changes = session.shared.mirror.subscribe();
    session.run(changes, inbox).await;
    session.leave();
}

/// What happens after a message or a change: go on, or close.
enum Next {
    Continue,
    Close,
}

struct Session {
    connection: u64,
    socket: WebSocket,
    channel: Channel,
    shared: Arc<Shared>,
    code: String,
    /// The master is showing this mirror's pairing code.
    pairing: bool,
    wrong_passwords: u32,
    /// Its secret, once signed in.
    secret: Option<String>,
    /// The options last sent, before signing in.
    options: Option<Reply>,
    /// Where the operator's messages for this mirror are put, once it has
    /// signed in.
    outbox: mpsc::UnboundedSender<Vec<u8>>,
}

impl Session {
    async fn run(
        &mut self,
        mut changes: watch::Receiver<PairingState>,
        mut inbox: mpsc::UnboundedReceiver<Vec<u8>>,
    ) {
        let state = changes.borrow_and_update().clone();
        if let Next::Close = self.changed(&state).await {
            return;
        }
        loop {
            let next = tokio::select! {
                message = self.socket.recv() => match message {
                    Some(Ok(Message::Binary(sealed))) => match self.open(&sealed) {
                        Some(request) => self.handle(request).await,
                        None => Next::Close,
                    },
                    Some(Ok(Message::Close(_)) | Err(_)) | None => Next::Close,
                    Some(Ok(_)) => Next::Continue,
                },
                changed = changes.changed() => match changed {
                    Ok(()) => {
                        let state = changes.borrow_and_update().clone();
                        self.changed(&state).await
                    }
                    Err(_) => Next::Close,
                },
                bytes = inbox.recv() => match bytes {
                    Some(bytes) => self.send(&Reply::Data(bytes)).await,
                    None => Next::Close,
                },
            };
            if let Next::Close = next {
                return;
            }
        }
    }

    fn open(&mut self, sealed: &[u8]) -> Option<Request> {
        let plain = self.channel.open(sealed)?;
        postcard::from_bytes(&plain).ok()
    }

    async fn handle(&mut self, request: Request) -> Next {
        if self.secret.is_some() {
            if let Request::Data(bytes) = request {
                let connection = self.connection;
                self.event(MirrorEvent::Data { connection, bytes });
            }
            return Next::Continue;
        }
        match request {
            Request::Pairing { name, build } if build == this_build() => {
                let allowed = may_start_pairing(&self.shared.mirror.borrow());
                match allowed {
                    Ok(()) => {
                        self.pairing = true;
                        let (connection, code) = (self.connection, self.code.clone());
                        let name = clean_name(&name);
                        self.event(MirrorEvent::Pairing {
                            connection,
                            name,
                            code,
                        });
                        Next::Continue
                    }
                    Err(reason) => self.refuse(reason).await,
                }
            }
            Request::SignIn {
                secret,
                name,
                build,
            } if build == this_build() => self.sign_in(secret, &name).await,
            Request::Pairing { .. } | Request::SignIn { .. } => {
                self.refuse(Refusal::DifferentVersion).await
            }
            Request::Pair { name, password } if self.pairing => self.pair(&name, &password).await,
            Request::Pair { .. } | Request::Data(_) => self.refuse(Refusal::NotSignedIn).await,
        }
    }

    async fn sign_in(&mut self, secret: String, name: &str) -> Next {
        let allowed = may_stay(&self.shared.mirror.borrow(), &secret);
        match allowed {
            Ok(()) => self.signed_in(secret, name).await,
            Err(reason) => self.refuse(reason).await,
        }
    }

    async fn pair(&mut self, name: &str, password: &str) -> Next {
        let allowed = may_pair(&self.shared.mirror.borrow(), password);
        match allowed {
            Err(Refusal::WrongPassword) => {
                sleep(WRONG_PASSWORD_WAIT).await;
                self.wrong_passwords += 1;
                let reply = Reply::Refused(Refusal::WrongPassword);
                if self.wrong_passwords >= WRONG_PASSWORDS_ALLOWED {
                    let _ = self.send(&reply).await;
                    return Next::Close;
                }
                self.send(&reply).await
            }
            Err(reason) => self.refuse(reason).await,
            Ok(()) => {
                let Ok(secret) = new_secret() else {
                    tracing::warn!("no random secret for a new mirror");
                    return Next::Close;
                };
                let name = clean_name(name);
                self.shared.mirror.send_modify(|state| {
                    state.devices.insert(secret.clone(), name.clone());
                });
                self.event(MirrorEvent::Paired {
                    name: name.clone(),
                    key: secret.clone(),
                });
                if let Next::Close = self
                    .send(&Reply::Paired {
                        secret: secret.clone(),
                    })
                    .await
                {
                    return Next::Close;
                }
                self.signed_in(secret, &name).await
            }
        }
    }

    /// Signed in: from now on the operator's messages reach it.
    async fn signed_in(&mut self, secret: String, name: &str) -> Next {
        self.end_pairing();
        self.secret = Some(secret.clone());
        self.shared
            .mirrors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(self.connection, self.outbox.clone());
        let next = self.send(&Reply::SignedIn).await;
        let connection = self.connection;
        self.event(MirrorEvent::SignedIn {
            connection,
            key: secret,
            name: clean_name(name),
        });
        next
    }

    /// The settings or devices changed: sign out a mirror that may no
    /// longer stay, or tell one not signed in what it may do now.
    async fn changed(&mut self, state: &PairingState) -> Next {
        if let Some(secret) = self.secret.clone() {
            return match may_stay(state, &secret) {
                Ok(()) => Next::Continue,
                Err(reason) => self.refuse(reason).await,
            };
        }
        if self.pairing {
            if state.stopped_pairings.contains(&self.connection) {
                return self.refuse(Refusal::PairingStopped).await;
            }
            if let Err(reason) = may_start_pairing(state) {
                return self.refuse(reason).await;
            }
        }
        let settings = &state.settings;
        let options = Reply::Options {
            allowed: settings.allowed,
            new_devices: settings.allowed && settings.allow_new_devices,
            password: settings.require_password,
        };
        if self.options.as_ref() == Some(&options) {
            return Next::Continue;
        }
        let next = self.send(&options).await;
        self.options = Some(options);
        next
    }

    async fn refuse(&mut self, reason: Refusal) -> Next {
        let _ = self.send(&Reply::Refused(reason)).await;
        Next::Close
    }

    async fn send(&mut self, reply: &Reply) -> Next {
        let Ok(plain) = postcard::to_stdvec(reply) else {
            return Next::Close;
        };
        let sealed = self.channel.seal(&plain);
        match self.socket.send(Message::Binary(sealed.into())).await {
            Ok(()) => Next::Continue,
            Err(_) => Next::Close,
        }
    }

    fn end_pairing(&mut self) {
        if self.pairing {
            self.pairing = false;
            let connection = self.connection;
            self.event(MirrorEvent::PairingEnded { connection });
        }
    }

    fn leave(&mut self) {
        self.end_pairing();
        let connection = self.connection;
        self.shared
            .mirror
            .send_if_modified(|state| state.stopped_pairings.remove(&connection));
        if self.secret.take().is_some() {
            self.shared
                .mirrors
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&connection);
            self.event(MirrorEvent::Left { connection });
        }
    }

    fn event(&self, event: MirrorEvent) {
        (self.shared.events)(Event::Mirror(event));
    }
}
