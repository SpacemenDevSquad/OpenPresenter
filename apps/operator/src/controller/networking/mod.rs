//! Settings → Connections → Networking and Remote Controller (ADR-0023): the
//! network server, and the remotes paired to it. The `network` crate does
//! the serving and the web remote's downloads; this decides when it runs,
//! does what remotes ask, and fetches the web remote when asked.

pub(crate) mod listening;
pub(crate) mod remote;
pub(crate) mod web_remote;

use std::collections::HashMap;
use std::thread::JoinHandle;

/// The server, while networking is on, and what is happening to it.
#[derive(Default)]
pub(crate) struct NetworkState {
    /// The running server.
    server: Option<network::Server>,
    /// It is being started on a thread of its own.
    starting: bool,
    /// The last server being stopped, on a thread of its own. The next one
    /// waits for it, so the port is free again.
    stopping: Option<JoinHandle<()>>,
    /// How many connections each signed-in device has open, by its key.
    connected: HashMap<String, usize>,
    /// The devices pairing now, with their codes.
    pairing: Vec<remote::Pairing>,
    /// The Web Remote is being downloaded or checked.
    fetching_web_remote: bool,
    /// How far downloading and unpacking it is (0 to 1), while it is.
    web_remote_progress: Option<f32>,
}
