//! The system's own dialogs: a message with buttons, and choosing files or
//! a folder to open or save.
//!
//! Each call waits for the answer, as the system's dialogs do. They must be
//! called on the thread that runs the window (the main thread on macOS).
//!
//! On macOS these are AppKit's alerts and open and save panels. A message
//! shows the app's icon; a warning or an error shows the caution triangle
//! with the app's icon on it. The panels filter by file extension the way
//! macOS 10.15 can, so nothing here needs a newer system.
//!
//! On Windows these are the system's open and save dialogs. Save adds the
//! first filter's extension when people leave it out.
//!
//! Limits: no dialog is attached to a window as a sheet, and a dialog can't
//! hold anything but its text and buttons.

mod files;
mod message;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod win32;

pub use files::FileDialog;
pub use message::{Answer, Buttons, Level, Message};
