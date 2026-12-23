//! One remote's WebSocket: signing in, then its requests, until it leaves
//! or may no longer stay.

use super::messages::{Refusal, Reply, Request};
use super::pairing::{clean_name, may_pair, may_stay, new_key};
use crate::Event;
use crate::server::Shared;
use axum::extract::ws::{Message, WebSocket};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{sleep, timeout};

/// How long a new connection has to pair or sign in.
const SIGN_IN_TIME: Duration = Duration::from_secs(10);
/// How long a wrong password waits before it is refused, so passwords
/// can't be tried quickly one after another.
const WRONG_PASSWORD_WAIT: Duration = Duration::from_secs(1);

/// Serves one remote until it leaves.
pub(crate) async fn serve(mut socket: WebSocket, shared: Arc<Shared>) {
    let Some(key) = sign_in(&mut socket, &shared).await else {
        return;
    };
    (shared.events)(Event::Connected { key: key.clone() });
    let mut changes = shared.remote.subscribe();
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    let action = serde_json::from_str::<Request>(&text)
                        .ok()
                        .and_then(|request| request.action());
                    if let Some(action) = action {
                        (shared.events)(Event::Action { key: key.clone(), action });
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            changed = changes.changed() => {
                if changed.is_err() {
                    break;
                }
                let allowed = may_stay(&changes.borrow_and_update(), &key);
                if let Err(reason) = allowed {
                    send(&mut socket, &Reply::Refused { reason }).await;
                    break;
                }
            }
        }
    }
    (shared.events)(Event::Disconnected { key });
}

/// Pairs or signs in the device from its first message. Returns its key, or
/// `None` once it has been refused.
async fn sign_in(socket: &mut WebSocket, shared: &Shared) -> Option<String> {
    let first = match timeout(SIGN_IN_TIME, socket.recv()).await {
        Ok(Some(Ok(Message::Text(text)))) => serde_json::from_str::<Request>(&text).ok(),
        _ => None,
    };
    let answer = match first {
        Some(Request::Pair { password, name }) => pair(shared, &password, &name).await,
        Some(Request::Hello { key }) => {
            may_stay(&shared.remote.borrow(), &key).map(|()| (key, Reply::Welcome))
        }
        _ => Err(Refusal::NotSignedIn),
    };
    match answer {
        Ok((key, reply)) => send(socket, &reply).await.then_some(key),
        Err(reason) => {
            send(socket, &Reply::Refused { reason }).await;
            None
        }
    }
}

async fn pair(shared: &Shared, password: &str, name: &str) -> Result<(String, Reply), Refusal> {
    let allowed = may_pair(&shared.remote.borrow(), password);
    if allowed == Err(Refusal::WrongPassword) {
        sleep(WRONG_PASSWORD_WAIT).await;
    }
    allowed?;
    let key = new_key().map_err(|error| {
        tracing::warn!("no random key for a new remote: {error}");
        Refusal::NotSignedIn
    })?;
    shared.remote.send_modify(|state| {
        state.keys.insert(key.clone());
    });
    (shared.events)(Event::Paired {
        name: clean_name(name),
        key: key.clone(),
    });
    Ok((key.clone(), Reply::Paired { key }))
}

/// Sends a reply. Returns false when the remote has gone.
async fn send(socket: &mut WebSocket, reply: &Reply) -> bool {
    match serde_json::to_string(reply) {
        Ok(text) => socket.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}
