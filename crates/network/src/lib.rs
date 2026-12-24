//! OpenPresenter's server on the local network (ADR-0023).
//!
//! It serves the files in the library's web-files folder (the remote's
//! pages) and lets remotes on phones and tablets move through slides over a
//! WebSocket. Devices pair once with the remote's password and then sign in
//! with the key they were given.
//!
//! Limits: it runs only while networking is turned on, inside the operator,
//! on its own threads; the output engine never depends on it. It speaks
//! plain HTTP, because browsers won't let a page served over HTTPS from the
//! internet reach a computer on the local network. It keeps no files of its
//! own: the operator stores the paired devices and is told what happens
//! through [`Event`]s.
//!
//! [`web_remote`] downloads the remote's pages from GitHub into the
//! web-files folder, only when the user asks.

mod address;
mod error;
mod event;
mod pages;
mod remote;
mod server;
pub mod web_remote;

pub use address::local_address;
pub use error::NetworkError;
pub use event::Event;
pub use remote::{RemoteAction, RemoteSettings};
pub use server::Server;
