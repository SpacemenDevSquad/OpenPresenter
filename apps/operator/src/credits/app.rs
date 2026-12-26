//! The libraries for the rest of the app, and for the network.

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
        "ashpd",
        "Open and save dialogs on Linux",
        "MIT",
        "https://github.com/bilelmoussaoui/ashpd",
    ),
    credit(
        "global-hotkey",
        "Hotkeys",
        MIT_APACHE,
        "https://github.com/tauri-apps/global-hotkey",
    ),
    credit(
        "qrcode",
        "The Web Remote's QR code",
        MIT_APACHE,
        "https://github.com/kennytm/qrcode-rust",
    ),
    credit(
        "ureq",
        "Checking for updates, downloading Bibles and the web remote",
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
        "macOS windows, menus and dialogs",
        "MIT",
        "https://github.com/madsmtm/objc2",
    ),
    credit(
        "windows, windows-numerics and windows-sys",
        "Windows windows and dialogs",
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

/// The server on the local network, for remotes (ADR-0023).
pub const NETWORK: &[Credit] = &[
    credit(
        "tokio",
        "Running the network server",
        "MIT",
        "https://tokio.rs",
    ),
    credit(
        "axum",
        "The network server",
        "MIT",
        "https://github.com/tokio-rs/axum",
    ),
    credit(
        "tower-http",
        "Serving the remote's pages",
        "MIT",
        "https://github.com/tower-rs/tower-http",
    ),
    credit(
        "tungstenite",
        "Talking to remotes",
        MIT_APACHE,
        "https://github.com/snapview/tungstenite-rs",
    ),
    credit(
        "getrandom",
        "The keys remotes sign in with",
        MIT_APACHE,
        "https://github.com/rust-random/getrandom",
    ),
    credit(
        "ring",
        "Encrypting remotes' connections",
        "Apache-2.0 and ISC",
        "https://github.com/briansmith/ring",
    ),
];
