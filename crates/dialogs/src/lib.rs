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
//! On Windows the open and save dialogs are the system's; Save adds the
//! first filter's extension when people leave it out. Messages are a
//! window of our own in the app's colors and font (`set_look`), with the
//! app's icon, or for a warning or an error our own triangle with the
//! app's icon on it. Windows' own message box can't show either; it is
//! only used if our window can't be made.
//!
//! On Linux the open and save dialogs are the desktop's, through its file
//! chooser portal. There are no messages here: Linux has no system message
//! box to ask for, so the app draws its own.
//!
//! Limits: no dialog is attached to a window as a sheet, and a dialog can't
//! hold anything but its text and buttons.

mod files;
mod message;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod win32;

pub use files::FileDialog;
pub use message::{Answer, Buttons, Level, Message};
#[cfg(target_os = "windows")]
pub use win32::look::{Look, Rgba, set_look};
