//! The libraries for the rest of the app.

use super::{Credit, MIT_APACHE, credit};

/// Everything else the operator does.
pub const THE_APP: &[Credit] = &[
    credit(
        "interprocess",
        "The operator talking to the output engine",
        "0BSD or Apache-2.0",
        "https://github.com/kotauskas/interprocess",
    ),
    credit(
        "rfd",
        "Open and save dialogs",
        "MIT",
        "https://github.com/PolyMeilex/rfd",
    ),
    credit(
        "global-hotkey",
        "Hotkeys",
        MIT_APACHE,
        "https://github.com/tauri-apps/global-hotkey",
    ),
    credit(
        "ureq",
        "Checking for updates, and downloading Bibles",
        MIT_APACHE,
        "https://github.com/algesten/ureq",
    ),
    credit(
        "rustls",
        "Secure connections for updates and Bibles",
        "Apache-2.0, ISC or MIT",
        "https://github.com/rustls/rustls",
    ),
    credit(
        "minisign-verify",
        "Checking that updates are genuine",
        "MIT",
        "https://github.com/jedisct1/rust-minisign-verify",
    ),
    credit(
        "chrono",
        "The time of day, for timers and log files",
        MIT_APACHE,
        "https://github.com/chronotope/chrono",
    ),
    credit(
        "sys-locale",
        "Listing Bible translations in your language first",
        MIT_APACHE,
        "https://github.com/1Password/sys-locale",
    ),
    credit(
        "jiff",
        "The time in the world's time zones, for text boxes showing it",
        "MIT or Unlicense",
        "https://github.com/BurntSushi/jiff",
    ),
    credit(
        "keepawake",
        "Keeping the screen awake",
        "MIT",
        "https://github.com/segevfiner/keepawake-rs",
    ),
    credit(
        "pollster",
        "Starting the graphics card",
        MIT_APACHE,
        "https://github.com/zesterer/pollster",
    ),
    credit(
        "bytemuck",
        "Data for the graphics card",
        "Zlib, MIT or Apache-2.0",
        "https://github.com/Lokathor/bytemuck",
    ),
    credit(
        "objc2",
        "macOS windows and menus",
        "MIT",
        "https://github.com/madsmtm/objc2",
    ),
    credit(
        "windows-sys",
        "Windows windows",
        MIT_APACHE,
        "https://github.com/microsoft/windows-rs",
    ),
    credit(
        "thiserror and anyhow",
        "Errors",
        MIT_APACHE,
        "https://github.com/dtolnay/anyhow",
    ),
    credit(
        "tracing",
        "Logs",
        "MIT",
        "https://github.com/tokio-rs/tracing",
    ),
];
