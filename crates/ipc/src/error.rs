//! What can go wrong.

/// Problems talking over the socket.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// The socket failed.
    #[error("connection error: {0}")]
    Io(#[from] std::io::Error),
    /// The other side sent something that isn't a valid message.
    #[error(transparent)]
    Protocol(#[from] protocol::ProtocolError),
    /// The other side sent a message longer than 64 MB.
    #[error("message too long")]
    TooLong,
    /// Something already answers on this socket: another output engine (or
    /// operator) is running for this user.
    #[error("another OpenPresenter is already running")]
    AlreadyRunning,
}
