//! What can go wrong starting the server.

/// Why the server couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    /// Another program is already listening on the port.
    #[error("port {0} is in use by another program")]
    PortTaken(u16),
    /// The system wouldn't let OpenPresenter listen on the port.
    #[error("couldn't listen on port {port}: {source}")]
    Listen {
        /// The port asked for.
        port: u16,
        /// What the system said.
        source: std::io::Error,
    },
    /// The server's threads couldn't be started.
    #[error("couldn't start the network server: {0}")]
    Threads(std::io::Error),
}
