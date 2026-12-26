//! Starting and stopping the server, and telling it about changes.

use crate::mirror::{self, serving};
use crate::pairing::{PairingSettings, PairingState};
use crate::remote::connection;
use crate::remote::controls::{ControlState, Controls, Picture};
use crate::remote::pictures::jpeg_base64;
use crate::remote::playlist::PlaylistOffer;
use crate::{Event, Identity, NetworkError, pages};
use axum::Router;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::response::Response;
use axum::routing::get;
use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, watch};

/// Where remotes open their WebSocket.
const REMOTE_SOCKET: &str = "/socket/remote";
/// The largest message a remote may send. Its messages are a few words.
const LARGEST_REMOTE_MESSAGE: usize = 4096;
/// The server's threads: enough for a few remotes now, and pictures later.
const THREADS: usize = 2;
/// The theme devices are told until the operator says which it is.
const DEFAULT_THEME: &str = "violet";
/// How long stopping waits for connections to close.
const STOP_TIME: Duration = Duration::from_secs(1);

/// What every connection shares.
pub(crate) struct Shared {
    /// The remote settings and paired devices. Connections watch it.
    pub(crate) remote: watch::Sender<PairingState>,
    /// The Mirroring settings and paired mirrors (ADR-0024). Mirrors'
    /// connections watch it.
    pub(crate) mirror: watch::Sender<PairingState>,
    /// Where to put messages for each signed-in mirror, by connection.
    pub(crate) mirrors: Mutex<HashMap<u64, mpsc::UnboundedSender<Vec<u8>>>>,
    /// What signed-in Controllers see. Connections watch it.
    pub(crate) controls: watch::Sender<ControlState>,
    /// OpenPresenter's UI theme, which every device is told and follows.
    pub(crate) theme: watch::Sender<String>,
    /// The open playlist, offered to signed-in Controllers.
    pub(crate) playlist: watch::Sender<Arc<PlaylistOffer>>,
    /// The next prop picture's number.
    next_picture: AtomicU64,
    /// OpenPresenter's signing key, for every connection's handshake.
    pub(crate) identity: Identity,
    /// The next connection's number, for telling pairings apart.
    pub(crate) next_connection: AtomicU64,
    /// Where events go.
    pub(crate) events: Box<dyn Fn(Event) + Send + Sync>,
    /// Browsers are given the web remote's pages.
    pub(crate) hosting: AtomicBool,
    /// Where the web remote's pages are.
    pub(crate) web_files: PathBuf,
}

/// The running server. Dropping it stops it.
pub struct Server {
    address: SocketAddr,
    shared: Arc<Shared>,
    runtime: Option<Runtime>,
}

impl Server {
    /// Listens on `port` on every network the computer is on, letting
    /// remotes in as `remote` allows, and serving the files in `web_files`
    /// while `hosting`. Remotes' handshakes are signed with `identity`.
    /// `devices` are the secrets and names of the devices paired before.
    /// `events` is called on the server's threads as things happen.
    ///
    /// The port is taken before this returns, so a port in use is reported
    /// here, as [`NetworkError::PortTaken`]. Port 0 picks a free one.
    pub fn start(
        port: u16,
        web_files: PathBuf,
        hosting: bool,
        identity: Identity,
        remote: PairingSettings,
        devices: impl IntoIterator<Item = (String, String)>,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self, NetworkError> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|source| {
            if source.kind() == ErrorKind::AddrInUse {
                NetworkError::PortTaken(port)
            } else {
                NetworkError::Listen { port, source }
            }
        })?;
        let listening = listener
            .set_nonblocking(true)
            .and_then(|()| listener.local_addr());
        let address = listening.map_err(|source| NetworkError::Listen { port, source })?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(THREADS)
            .thread_name("network")
            .enable_io()
            .enable_time()
            .build()
            .map_err(NetworkError::Threads)?;
        let state = PairingState {
            settings: remote,
            devices: devices.into_iter().collect(),
            stopped_pairings: HashSet::new(),
        };
        let shared = Arc::new(Shared {
            remote: watch::Sender::new(state),
            mirror: watch::Sender::new(PairingState::default()),
            mirrors: Mutex::new(HashMap::new()),
            controls: watch::Sender::new(ControlState::default()),
            theme: watch::Sender::new(DEFAULT_THEME.to_owned()),
            playlist: watch::Sender::new(Arc::new(PlaylistOffer::Nothing)),
            next_picture: AtomicU64::new(0),
            identity,
            next_connection: AtomicU64::new(0),
            events: Box::new(events),
            hosting: AtomicBool::new(hosting),
            web_files: web_files.clone(),
        });
        // The pages only while hosting; the socket, added after the layer,
        // always.
        let router = pages::serve_files(Router::new(), web_files)
            .layer(axum::middleware::from_fn_with_state(
                Arc::clone(&shared),
                pages::only_while_hosting,
            ))
            .route(REMOTE_SOCKET, get(remote_socket))
            .route(mirror::MIRROR_SOCKET, get(mirror_socket))
            .with_state(Arc::clone(&shared));
        let listener = {
            let _inside = runtime.enter();
            tokio::net::TcpListener::from_std(listener)
                .map_err(|source| NetworkError::Listen { port, source })?
        };
        runtime.spawn(async move {
            if let Err(error) = axum::serve(listener, router).await {
                tracing::warn!("the network server stopped: {error}");
            }
        });
        tracing::info!("listening on port {}", address.port());
        Ok(Self {
            address,
            shared,
            runtime: Some(runtime),
        })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// Changes how remotes may connect. Devices that may no longer stay are
    /// signed out.
    pub fn set_remote(&self, settings: PairingSettings) {
        self.shared
            .remote
            .send_modify(|state| state.settings = settings);
    }

    /// Starts or stops giving browsers the web remote's pages. Remotes that
    /// are connected stay connected.
    pub fn set_hosting(&self, on: bool) {
        self.shared.hosting.store(on, Ordering::Relaxed);
    }

    /// Tells every device, connected now or later, OpenPresenter's UI
    /// theme by the name the settings keep ("violet", "dark", "orange").
    pub fn set_theme(&self, theme: &str) {
        self.shared.theme.send_if_modified(|current| {
            if current == theme {
                return false;
            }
            theme.clone_into(current);
            true
        });
    }

    /// Changes what signed-in Controllers see. Each is sent only the parts
    /// that changed; nothing is sent if nothing did. Pictures of props no
    /// longer listed are dropped.
    pub fn set_controls(&self, controls: Controls) {
        self.shared.controls.send_if_modified(|state| {
            if state.controls == controls {
                return false;
            }
            state
                .pictures
                .retain(|prop, _| controls.props.iter().any(|listed| listed.id == *prop));
            state.controls = controls;
            true
        });
    }

    /// Offers `offer` to every signed-in Controller, to fetch the pieces
    /// it lacks. Nothing is sent if it is the one offered already.
    pub fn set_playlist(&self, offer: PlaylistOffer) {
        self.shared
            .playlist
            .send_if_modified(|current| PlaylistOffer::replace(current, offer));
    }

    /// Gives prop `prop` the picture `width` × `height`, with premultiplied
    /// `rgba` pixels. It is made into a small JPEG on the server's threads,
    /// and each Controller is sent it once.
    pub fn set_prop_picture(&self, prop: i64, width: u32, height: u32, rgba: Vec<u8>) {
        let Some(runtime) = &self.runtime else {
            return;
        };
        let shared = Arc::clone(&self.shared);
        runtime.spawn_blocking(move || {
            let Some(jpeg) = jpeg_base64(width, height, &rgba) else {
                tracing::warn!(prop, "couldn't make a prop's picture for remotes");
                return;
            };
            let number = shared.next_picture.fetch_add(1, Ordering::Relaxed);
            shared.controls.send_modify(|state| {
                state.pictures.insert(
                    prop,
                    Picture {
                        number,
                        jpeg: jpeg.into(),
                    },
                );
            });
        });
    }

    /// Stops letting the device with `key` sign in, and signs it out.
    pub fn forget_device(&self, key: &str) {
        self.shared.remote.send_modify(|state| {
            state.devices.remove(key);
        });
    }

    /// Stops the pairing on `connection` (from [`Event::Pairing`]): the
    /// device is told, and its connection closes.
    pub fn stop_pairing(&self, connection: u64) {
        self.shared.remote.send_modify(|state| {
            state.stopped_pairings.insert(connection);
        });
    }

    /// Changes how mirrors may connect, and which are paired (their
    /// secrets and names). Mirrors that may no longer stay are signed out.
    pub fn set_mirroring(
        &self,
        settings: PairingSettings,
        devices: impl IntoIterator<Item = (String, String)>,
    ) {
        let devices = devices.into_iter().collect();
        self.shared.mirror.send_modify(|state| {
            state.settings = settings;
            state.devices = devices;
        });
    }

    /// Stops the mirror pairing on `connection`: it is told, and its
    /// connection closes.
    pub fn stop_mirror_pairing(&self, connection: u64) {
        self.shared.mirror.send_modify(|state| {
            state.stopped_pairings.insert(connection);
        });
    }

    /// Sends `bytes` to the signed-in mirror on `connection`, if it is still
    /// there.
    pub fn send_to_mirror(&self, connection: u64, bytes: Vec<u8>) {
        if let Some(outbox) = self.mirror_outboxes().get(&connection) {
            let _ = outbox.send(bytes);
        }
    }

    /// Sends `bytes` to every signed-in mirror but the one on `except`.
    pub fn send_to_mirrors(&self, bytes: &[u8], except: Option<u64>) {
        for (connection, outbox) in self.mirror_outboxes().iter() {
            if Some(*connection) != except {
                let _ = outbox.send(bytes.to_vec());
            }
        }
    }

    fn mirror_outboxes(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<u64, mpsc::UnboundedSender<Vec<u8>>>> {
        self.shared
            .mirrors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Stops listening and closes every connection. The port is free again
    /// when this returns.
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(STOP_TIME);
            tracing::info!("stopped listening on port {}", self.address.port());
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shut_down();
    }
}

async fn remote_socket(upgrade: WebSocketUpgrade, State(shared): State<Arc<Shared>>) -> Response {
    upgrade
        .max_message_size(LARGEST_REMOTE_MESSAGE)
        .on_upgrade(move |socket| connection::serve(socket, shared))
}

async fn mirror_socket(upgrade: WebSocketUpgrade, State(shared): State<Arc<Shared>>) -> Response {
    upgrade
        .max_message_size(mirror::LARGEST_MESSAGE)
        .max_frame_size(mirror::LARGEST_MESSAGE)
        .on_upgrade(move |socket| serving::serve(socket, shared))
}

#[cfg(test)]
#[path = "../tests/unit/server.rs"]
mod tests;
