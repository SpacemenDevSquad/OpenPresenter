//! One remote's WebSocket: its channel, then pairing or signing in, then
//! its requests, until it leaves or may no longer stay.

use super::RemoteState;
use super::controls::{ControlState, Sent};
use super::messages::{Refusal, Reply, Request};
use super::pairing::{clean_name, may_pair, may_start_pairing, may_stay, new_secret, options};
use super::playlist::{self, Playlist};
use super::secure::{Channel, Secured, handshake};
use crate::Event;
use crate::server::Shared;
use axum::extract::ws::{Message, WebSocket};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};
use tokio::sync::watch;
use tokio::time::sleep;

/// How long a wrong password waits before it is refused, so passwords
/// can't be tried quickly one after another.
const WRONG_PASSWORD_WAIT: Duration = Duration::from_secs(1);
/// Wrong passwords one connection may give before it is closed.
const WRONG_PASSWORDS_ALLOWED: u32 = 5;

/// Serves one remote until it leaves.
pub(crate) async fn serve(mut socket: WebSocket, shared: Arc<Shared>) {
    let Some(Secured { channel, code }) = handshake(&mut socket, &shared.identity).await else {
        return;
    };
    let changes = shared.remote.subscribe();
    let controls = shared.controls.subscribe();
    let theme = shared.theme.subscribe();
    let playlist = shared.playlist.subscribe();
    let mut session = Session {
        controls,
        theme,
        playlist,
        sent: None,
        connection: shared.next_connection.fetch_add(1, Ordering::Relaxed),
        socket,
        channel,
        shared,
        code,
        pairing: false,
        pairing_name: String::new(),
        wrong_passwords: 0,
        secret: None,
        options: None,
    };
    session.run(changes).await;
    session.leave();
}

/// What happens after a message or a change: go on, or close.
enum Next {
    Continue,
    Close,
}

struct Session {
    /// OpenPresenter's UI theme, which every device follows.
    theme: watch::Receiver<String>,
    /// What Controllers see.
    controls: watch::Receiver<ControlState>,
    /// What this one was sent of it, once signed in.
    sent: Option<Sent>,
    /// The open playlist, offered once signed in.
    playlist: watch::Receiver<Option<Arc<Playlist>>>,
    connection: u64,
    socket: WebSocket,
    channel: Channel,
    shared: Arc<Shared>,
    code: String,
    /// OpenPresenter is showing this device's pairing code.
    pairing: bool,
    /// The name OpenPresenter shows beside the code.
    pairing_name: String,
    wrong_passwords: u32,
    /// The device's secret, once signed in.
    secret: Option<String>,
    /// The options last sent, before signing in.
    options: Option<Reply>,
}

impl Session {
    async fn run(&mut self, mut changes: watch::Receiver<RemoteState>) {
        if let Next::Close = self.send_theme().await {
            return;
        }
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
                changed = self.theme.changed() => match changed {
                    Ok(()) => self.send_theme().await,
                    Err(_) => Next::Close,
                },
                changed = self.controls.changed() => match changed {
                    Ok(()) => self.send_controls().await,
                    Err(_) => Next::Close,
                },
                changed = self.playlist.changed() => match changed {
                    Ok(()) => self.offer_playlist().await,
                    Err(_) => Next::Close,
                },
            };
            if let Next::Close = next {
                return;
            }
        }
    }

    /// The request in `sealed`, or `None` if it can't be opened or read.
    fn open(&mut self, sealed: &[u8]) -> Option<Request> {
        let plain = self.channel.open(sealed)?;
        serde_json::from_slice(&plain).ok()
    }

    async fn handle(&mut self, request: Request) -> Next {
        if let Some(secret) = self.secret.clone() {
            return match request {
                Request::Rename { name } => {
                    self.rename(secret, &name);
                    Next::Continue
                }
                Request::Fetch { names } => self.send_pieces(&names).await,
                request => {
                    if let Some(action) = request.action() {
                        self.event(Event::Action {
                            key: secret,
                            action,
                        });
                    }
                    Next::Continue
                }
            };
        }
        match request {
            Request::SignIn { secret, name } => self.sign_in(secret, &name).await,
            Request::Pairing { name } => {
                let allowed = may_start_pairing(&self.shared.remote.borrow());
                self.start_pairing(allowed, &name).await
            }
            Request::Pair { name, password } => self.pair(&name, &password).await,
            _ => self.refuse(Refusal::NotSignedIn).await,
        }
    }

    async fn start_pairing(&mut self, allowed: Result<(), Refusal>, name: &str) -> Next {
        match allowed {
            Ok(()) => {
                // Sent again as the name is typed: only a change is shown.
                let name = clean_name(name);
                if self.pairing && name == self.pairing_name {
                    return Next::Continue;
                }
                self.pairing = true;
                self.pairing_name = name.clone();
                let (connection, code) = (self.connection, self.code.clone());
                self.event(Event::Pairing {
                    connection,
                    name,
                    code,
                });
                Next::Continue
            }
            Err(reason) => self.refuse(reason).await,
        }
    }

    async fn sign_in(&mut self, secret: String, name: &str) -> Next {
        let allowed = may_stay(&self.shared.remote.borrow(), &secret);
        match allowed {
            Ok(()) => {
                self.signed_in(secret.clone());
                if !name.trim().is_empty() {
                    self.rename(secret, name);
                }
                self.send(&Reply::SignedIn).await;
                self.start_controls().await
            }
            Err(reason) => self.refuse(reason).await,
        }
    }

    /// The device named itself: kept, and told to OpenPresenter if it
    /// changed. Devices choose their own names.
    fn rename(&mut self, secret: String, name: &str) {
        let name = clean_name(name);
        let changed =
            self.shared
                .remote
                .send_if_modified(|state| match state.devices.get_mut(&secret) {
                    Some(known) if *known != name => {
                        known.clone_from(&name);
                        true
                    }
                    _ => false,
                });
        if changed {
            self.event(Event::Renamed { key: secret, name });
        }
    }

    async fn pair(&mut self, name: &str, password: &str) -> Next {
        let allowed = may_pair(&self.shared.remote.borrow(), password);
        match allowed {
            Err(Refusal::WrongPassword) => {
                sleep(WRONG_PASSWORD_WAIT).await;
                self.wrong_passwords += 1;
                let reply = Reply::Refused {
                    reason: Refusal::WrongPassword,
                };
                if self.wrong_passwords >= WRONG_PASSWORDS_ALLOWED {
                    let _ = self.send(&reply).await;
                    return Next::Close;
                }
                self.send(&reply).await
            }
            Err(reason) => self.refuse(reason).await,
            Ok(()) => {
                let Ok(secret) = new_secret() else {
                    tracing::warn!("no random secret for a new remote");
                    return Next::Close;
                };
                let name = clean_name(name);
                self.shared.remote.send_modify(|state| {
                    state.devices.insert(secret.clone(), name.clone());
                });
                self.event(Event::Paired {
                    name: name.clone(),
                    key: secret.clone(),
                });
                self.signed_in(secret.clone());
                self.send(&Reply::Paired { secret }).await;
                self.start_controls().await
            }
        }
    }

    fn signed_in(&mut self, secret: String) {
        self.end_pairing();
        self.secret = Some(secret.clone());
        self.event(Event::Connected { key: secret });
    }

    /// The settings or devices changed: sign out a device that may no
    /// longer stay, or tell one not signed in what it may do now.
    async fn changed(&mut self, state: &RemoteState) -> Next {
        if let Some(secret) = &self.secret {
            match may_stay(state, secret) {
                Ok(()) => Next::Continue,
                Err(reason) => self.refuse(reason).await,
            }
        } else {
            if self.pairing {
                if state.stopped_pairings.contains(&self.connection) {
                    return self.refuse(Refusal::PairingStopped).await;
                }
                if let Err(reason) = may_start_pairing(state) {
                    return self.refuse(reason).await;
                }
            }
            let options = options(state);
            if self.options.as_ref() == Some(&options) {
                return Next::Continue;
            }
            let next = self.send(&options).await;
            self.options = Some(options);
            next
        }
    }

    /// Tells the device the theme, first and whenever it changes.
    async fn send_theme(&mut self) -> Next {
        let name = self.theme.borrow_and_update().clone();
        self.send(&Reply::Theme { name }).await
    }

    /// Signed in: everything a Controller sees, from the start, then the
    /// open playlist.
    async fn start_controls(&mut self) -> Next {
        self.sent = Some(Sent::default());
        if let Next::Close = self.send_controls().await {
            return Next::Close;
        }
        self.offer_playlist().await
    }

    /// Tells a signed-in Controller which playlist is open, and its pieces.
    async fn offer_playlist(&mut self) -> Next {
        let offer = playlist::offer(self.playlist.borrow_and_update().as_deref());
        if self.sent.is_none() {
            return Next::Continue;
        }
        self.send(&offer).await
    }

    /// Sends the open playlist's pieces named `names`, each sealed on its
    /// own; says which can't be.
    async fn send_pieces(&mut self, names: &[String]) -> Next {
        for name in names {
            let Some(open) = self.playlist.borrow().clone() else {
                return Next::Continue;
            };
            let read = playlist::read(&open, name).await;
            let sent = match read.and_then(|bytes| playlist::piece(name, &bytes)) {
                Some(plain) => self.send_sealed(&plain).await,
                None => self.send(&Reply::Missing { name: name.clone() }).await,
            };
            if let Next::Close = sent {
                return Next::Close;
            }
        }
        Next::Continue
    }

    /// Sends a signed-in Controller what changed in what it sees.
    async fn send_controls(&mut self) -> Next {
        let state = self.controls.borrow_and_update().clone();
        let replies = match &mut self.sent {
            Some(sent) => sent.replies(&state, SystemTime::now()),
            None => return Next::Continue,
        };
        for reply in &replies {
            if let Next::Close = self.send(reply).await {
                return Next::Close;
            }
        }
        Next::Continue
    }

    /// Sends `reason` and closes.
    async fn refuse(&mut self, reason: Refusal) -> Next {
        let _ = self.send(&Reply::Refused { reason }).await;
        Next::Close
    }

    /// Seals and sends `reply`. Closes when the remote has gone.
    async fn send(&mut self, reply: &Reply) -> Next {
        let Ok(text) = serde_json::to_vec(reply) else {
            return Next::Close;
        };
        self.send_sealed(&text).await
    }

    /// Seals and sends `plain`. Closes when the remote has gone.
    async fn send_sealed(&mut self, plain: &[u8]) -> Next {
        let sealed = self.channel.seal(plain);
        match self.socket.send(Message::Binary(sealed.into())).await {
            Ok(()) => Next::Continue,
            Err(_) => Next::Close,
        }
    }

    fn end_pairing(&mut self) {
        if self.pairing {
            self.pairing = false;
            let connection = self.connection;
            self.event(Event::PairingEnded { connection });
        }
    }

    /// The connection closed.
    fn leave(&mut self) {
        self.end_pairing();
        let connection = self.connection;
        self.shared
            .remote
            .send_if_modified(|state| state.stopped_pairings.remove(&connection));
        if let Some(key) = self.secret.take() {
            self.event(Event::Disconnected { key });
        }
    }

    fn event(&self, event: Event) {
        (self.shared.events)(event);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/remote/connection.rs"]
mod tests;
