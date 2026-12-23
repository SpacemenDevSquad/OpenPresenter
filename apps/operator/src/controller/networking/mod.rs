//! Settings → Connections → Networking and Remote Control (ADR-0023): the
//! network server, and the remotes paired to it. The `network` crate does
//! the serving; this decides when it runs and does what remotes ask.

pub(crate) mod listening;
pub(crate) mod remote;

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
}
