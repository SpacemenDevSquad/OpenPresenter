//! # OpenPresenter IPC
//!
//! The local socket between the operator and the output engine (ADR-0001).
//! Both apps use this crate, so the transport is written once.
//!
//! - [`SocketName::for_current_user`] is the one name both sides use.
//! - The output engine calls [`Server::listen`] and [`Server::accept`].
//! - The operator calls [`connect`].
//! - Each connection is a [`LineReader`] and a [`LineWriter`] that read and
//!   write protocol messages, one line of JSON each.
//! - [`SocketName::for_operator`] is a second socket, only between copies of
//!   the operator: a second copy started to open a file hands it to the one
//!   already running and quits (ADR-0019). It carries no protocol messages
//!   and never reaches the output engine.
//!
//! Everything here blocks, so callers run it on their own threads, never on
//! a render thread.
//!
//! ## Privacy
//!
//! Each user gets their own socket. On macOS and Linux it is a socket file
//! in a folder only that user can open; on Windows it is a named pipe, which
//! by default only its creator can write to. Another user on the same
//! computer can't control your projector.

use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{ListenerOptions, Name, Stream};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Longest message accepted. Presentations are sent as text; media will be
/// referenced, not sent. This only stops a broken peer from using up memory.
const MAX_LINE_BYTES: usize = 64 * 1024 * 1024;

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

/// Where the socket lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketName {
    /// A socket file (macOS, Linux).
    Path(PathBuf),
    /// A named pipe name (Windows).
    Pipe(String),
}

impl SocketName {
    /// The socket for the current user.
    pub fn for_current_user() -> Self {
        Self::with_suffix("")
    }

    /// The operator's own socket for the current user: one running operator
    /// receives files opened by a second copy (ADR-0019).
    pub fn for_operator() -> Self {
        Self::with_suffix("-operator")
    }

    /// A separate socket for tests, so they never touch a running app.
    pub fn for_test(test_name: &str) -> Self {
        Self::with_suffix(&format!("-test-{test_name}-{}", std::process::id()))
    }

    #[cfg(windows)]
    fn with_suffix(suffix: &str) -> Self {
        Self::Pipe(format!("openpresenter-{}{suffix}", user_name()))
    }

    #[cfg(not(windows))]
    fn with_suffix(suffix: &str) -> Self {
        Self::Path(user_socket_folder().join(format!("openpresenter{suffix}.sock")))
    }

    fn to_name(&self) -> std::io::Result<Name<'_>> {
        match self {
            Self::Path(path) => {
                use interprocess::local_socket::{GenericFilePath, ToFsName};
                path.as_path().to_fs_name::<GenericFilePath>()
            }
            Self::Pipe(name) => {
                use interprocess::local_socket::{GenericNamespaced, ToNsName};
                name.as_str().to_ns_name::<GenericNamespaced>()
            }
        }
    }
}

/// A folder only the current user can open: `TMPDIR` on macOS (per-user),
/// `XDG_RUNTIME_DIR` on Linux, or the shared temporary folder as a last
/// resort (the socket name then includes the user name).
#[cfg(not(windows))]
fn user_socket_folder() -> PathBuf {
    let from_env = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let preferred = if cfg!(target_os = "macos") {
        from_env("TMPDIR")
    } else {
        from_env("XDG_RUNTIME_DIR")
    };
    preferred.unwrap_or_else(|| std::env::temp_dir().join(format!("openpresenter-{}", user_name())))
}

/// The user's login name, made safe for a file or pipe name.
fn user_name() -> String {
    let name = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}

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
struct SharedStream(Arc<Stream>);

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

/// Reads one message per line.
pub struct LineReader {
    reader: BufReader<SharedStream>,
    line: String,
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
    writer: SharedStream,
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
mod tests {
    use super::*;
    use protocol::{ClientMessage, Command, PROTOCOL_VERSION, ServerMessage};

    /// What a second copy of the operator sends the running one (ADR-0019):
    /// the files to open, on its own socket.
    #[test]
    fn a_second_copy_hands_its_files_over() {
        let name = SocketName::for_test("hand-over");
        let server = Server::listen(&name).expect("listens");
        assert!(
            matches!(Server::listen(&name), Err(IpcError::AlreadyRunning)),
            "only one copy listens"
        );
        // The check above connected and left at once: like the running
        // operator, skip connections that send nothing.
        let waiter = std::thread::spawn(move || {
            loop {
                let (mut reader, _writer) = server.accept().expect("accepts");
                if let Some(files) = reader.read::<Vec<String>>().expect("reads") {
                    return files;
                }
            }
        });
        let (_reader, mut writer) = connect(&name).expect("connects");
        let files = vec![
            "/Users/me/Sunday.opp".to_string(),
            "C:\\Songs\\Hymns.oplib".to_string(),
        ];
        writer.write(&files).expect("writes");
        assert_eq!(waiter.join().expect("joins"), files);
    }

    #[test]
    fn messages_travel_both_ways() {
        let name = SocketName::for_test("both-ways");
        let server = Server::listen(&name).expect("listens");
        let server_thread = std::thread::spawn(move || {
            let (mut reader, mut writer) = server.accept().expect("accepts");
            let hello: ClientMessage = reader.read().expect("reads").expect("a message");
            writer
                .write(&ServerMessage::Rejected {
                    reason: format!("got {hello:?}"),
                    server_version: PROTOCOL_VERSION,
                })
                .expect("writes");
            let next: Option<ClientMessage> = reader.read().expect("reads");
            assert_eq!(next, Some(ClientMessage::Command(Command::Next)));
            let end: Option<ClientMessage> = reader.read().expect("reads");
            assert_eq!(end, None, "client hung up");
        });

        let (mut reader, mut writer) = connect(&name).expect("connects");
        writer
            .write(&ClientMessage::Hello {
                protocol_version: PROTOCOL_VERSION,
                client: "test".into(),
            })
            .expect("writes");
        let reply: ServerMessage = reader.read().expect("reads").expect("a message");
        assert!(matches!(reply, ServerMessage::Rejected { .. }));
        writer
            .write(&ClientMessage::Command(Command::Next))
            .expect("writes");
        drop(writer);
        drop(reader);
        server_thread.join().expect("server thread");
    }

    #[test]
    fn a_second_server_sees_the_first() {
        let name = SocketName::for_test("second");
        let first = Server::listen(&name).expect("listens");
        assert!(matches!(
            Server::listen(&name),
            Err(IpcError::AlreadyRunning)
        ));
        drop(first);
    }

    #[test]
    fn connecting_with_no_server_fails_at_once() {
        assert!(connect(&SocketName::for_test("nobody")).is_err());
    }

    #[test]
    fn large_presentations_fit_in_one_message() {
        let name = SocketName::for_test("large");
        let server = Server::listen(&name).expect("listens");
        let text = "A line of lyrics that repeats\n".repeat(20_000);
        let presentation = model::Presentation {
            items: vec![model::Item::deck(
                "Big",
                model::SlideSize::default(),
                vec![model::Slide::from_text(text, model::SlideSize::default())],
            )],
        };
        let expected = presentation.clone();
        let server_thread = std::thread::spawn(move || {
            let (mut reader, _writer) = server.accept().expect("accepts");
            let message: ClientMessage = reader.read().expect("reads").expect("a message");
            assert_eq!(
                message,
                ClientMessage::Command(Command::LoadPresentation {
                    name: "big".into(),
                    presentation: expected,
                })
            );
        });
        let (_reader, mut writer) = connect(&name).expect("connects");
        writer
            .write(&ClientMessage::Command(Command::LoadPresentation {
                name: "big".into(),
                presentation,
            }))
            .expect("writes");
        server_thread.join().expect("server thread");
    }
}
