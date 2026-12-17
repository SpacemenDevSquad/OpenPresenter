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

mod connection;
mod error;
mod lines;
mod socket_name;

pub use connection::{Server, connect};
pub use error::IpcError;
pub use lines::{LineReader, LineWriter};
pub use socket_name::SocketName;
