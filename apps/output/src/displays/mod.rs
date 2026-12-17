//! The displays connected to this computer.

pub(crate) mod connected;
pub(crate) mod list;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod ring;
