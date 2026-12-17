//! # OpenPresenter protocol
//!
//! The one shared language spoken between OpenPresenter processes.
//!
//! The operator app and the output engine run as **separate processes** and
//! talk only through the types defined here: [`Command`]s go to the output
//! engine ("go to slide 4", "black"), and [`Event`]s come back ("the live
//! slide changed", "a display was connected"). A future network remote will
//! speak this same protocol, so every command must make sense coming from
//! another device. See ADR-0001.
//!
//! ## On the wire
//!
//! One JSON message per line ([`encode_line`], [`decode_line`]).
//!
//! 1. The client sends [`ClientMessage::Hello`] with its [`PROTOCOL_VERSION`].
//! 2. The output answers [`ServerMessage::Welcome`] with the full current
//!    state, or [`ServerMessage::Rejected`] if the versions differ. Both
//!    programs come from one install, so a difference means a broken
//!    install: the output quits, and the operator asks the user to
//!    reinstall and quits.
//! 3. The client sends [`ClientMessage::Command`]s. Every client receives
//!    every [`ServerMessage::Event`].
//!
//! Commands set state rather than toggle it (`SetBlack { on: true }`, not
//! "toggle black"), so a remote that repeats a message can't flip things
//! back by accident.
//!
//! ## Boundaries
//!
//! - Depends on `model` for slide data.
//! - No I/O, no transport code. The socket lives in `crates/ipc`.
//! - **Every change to a message bumps [`PROTOCOL_VERSION`]** once a
//!   version has been released.
//!
//! ## Versions
//!
//! - 1: OpenPresenter 1.0 (ADR-0004). The pre-release versions (up to 34)
//!   are gone; the two programs always come from the same build.

mod commands;
mod displays;
mod events;
mod messages;
mod props;

pub use commands::{Command, DISPLAY_TRIAL_SECONDS, DisplayScreen};
pub use displays::{CaptureSpot, DisplayInfo};
pub use events::{Event, LiveState, OutputState, Playback};
pub use messages::{
    ClientMessage, PROTOCOL_VERSION, ProtocolError, ServerMessage, decode_line, encode_line,
};
pub use props::{PropPlace, PropShown};
