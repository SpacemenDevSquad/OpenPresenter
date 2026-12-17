//! Connecting, from either side.

use crate::error::IpcError;
use crate::lines::{LineReader, LineWriter};
use crate::socket_name::SocketName;
use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{ListenerOptions, Stream};
use std::io::{BufReader, Read, Write};
use std::sync::Arc;
use std::time::Duration;

/// The output engine's end: accepts connections.
pub struct Server {
    listener: interprocess::local_socket::Listener,
}

impl Server {
    /// Starts listening. Fails with [`IpcError::AlreadyRunning`] if another
    /// program answers on `name`. A socket file left behind by a crash
    /// is replaced.
    pub fn listen(name: &SocketName) -> Result<Self, IpcError> {
        if let SocketName::Path(path) = name
            && let Some(folder) = path.parent()
        {
            std::fs::create_dir_all(folder)?;
        }
        if Stream::connect(name.to_name()?).is_ok() {
            return Err(IpcError::AlreadyRunning);
        }
        let listener = ListenerOptions::new()
            .name(name.to_name()?)
            // Nobody answered above, so a leftover socket file is stale.
            .try_overwrite(true)
            .max_spin_time(Duration::from_secs(1))
            .create_sync()?;
        Ok(Self { listener })
    }

    /// Waits for the next client. Blocks.
    pub fn accept(&self) -> Result<(LineReader, LineWriter), IpcError> {
        Ok(split(self.listener.accept()?))
    }
}

/// The operator's end: connects to a running output engine. Fails at once
/// if none is listening.
pub fn connect(name: &SocketName) -> Result<(LineReader, LineWriter), IpcError> {
    Ok(split(Stream::connect(name.to_name()?)?))
}

fn split(stream: Stream) -> (LineReader, LineWriter) {
    // Reading and writing need separate owners (often separate threads).
    // `&Stream` can both read and write, so both ends share one stream. The
    // connection closes when both ends are dropped.
    let shared = SharedStream(Arc::new(stream));
    (
        LineReader {
            reader: BufReader::new(shared.clone()),
            line: String::new(),
        },
        LineWriter { writer: shared },
    )
}

/// One socket shared by a [`LineReader`] and a [`LineWriter`].
#[derive(Clone)]
pub(crate) struct SharedStream(Arc<Stream>);

impl Read for SharedStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        (&*self.0).read(buffer)
    }
}

impl Write for SharedStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        (&*self.0).write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        (&*self.0).flush()
    }
}

#[cfg(test)]
#[path = "../tests/unit/connection.rs"]
mod tests;
