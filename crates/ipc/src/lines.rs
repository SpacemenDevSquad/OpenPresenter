//! Reading and writing lines.

use crate::connection::SharedStream;
use crate::error::IpcError;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io::{BufRead, BufReader, Read, Write};

/// Longest message accepted. Presentations are sent as text; media will be
/// referenced, not sent. This only stops a broken peer from using up memory.
const MAX_LINE_BYTES: usize = 64 * 1024 * 1024;

/// Reads one message per line.
pub struct LineReader {
    pub(crate) reader: BufReader<SharedStream>,
    pub(crate) line: String,
}

impl LineReader {
    /// Waits for the next message. `Ok(None)` means the other side closed
    /// the connection.
    pub fn read<T: DeserializeOwned>(&mut self) -> Result<Option<T>, IpcError> {
        self.line.clear();
        let read = (&mut self.reader)
            .take(MAX_LINE_BYTES as u64 + 1)
            .read_line(&mut self.line)?;
        if read == 0 {
            return Ok(None);
        }
        if self.line.len() > MAX_LINE_BYTES {
            return Err(IpcError::TooLong);
        }
        Ok(Some(protocol::decode_line(&self.line)?))
    }
}

/// Writes one message per line.
pub struct LineWriter {
    pub(crate) writer: SharedStream,
}

impl LineWriter {
    /// Sends a message.
    pub fn write<T: Serialize>(&mut self, message: &T) -> Result<(), IpcError> {
        let line = protocol::encode_line(message)?;
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/lines.rs"]
mod tests;
