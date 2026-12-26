//! OpenPresenter's server on the local network (ADR-0023).
//!
//! It serves the files in the library's web-files folder (the remote's
//! pages) and lets remotes on other devices move through slides and use
//! the quick menu ([`Controls`]) over a WebSocket, and draw the live slide
//! from the open [`Playlist`], sent ahead. Each connection makes its own encrypted channel; devices pair
//! once as a Controller, with the password if one is required, and then
//! sign in with the secret they were given.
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
mod mirror;
mod pages;
mod pairing;
mod remote;
mod secure;
mod server;
pub mod web_remote;

pub use address::local_address;
pub use error::NetworkError;
pub use event::Event;
pub use mirror::MirrorEvent;
pub use mirror::client::{Master, MirrorClient, MirrorEnd, MirrorUpdate};
pub use pairing::{PairingSettings, Refusal, clean_name};
pub use remote::RemoteAction;
pub use remote::controls::{
    Controls, LiveSlide, MacroButton, PropButton, SlideButtons, TimerRow, TimerTime,
};
pub use remote::playlist::{Playlist, PlaylistItem, PlaylistOffer, PlaylistSource};
pub use secure::{Identity, IdentityError};
pub use server::Server;

/// The test remote the remotes' and the server's tests connect with.
#[cfg(test)]
#[path = "../tests/unit/remote/client.rs"]
mod test_remote;
