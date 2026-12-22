//! # OpenPresenter output engine
//!
//! The process that puts content on screens: a fullscreen window on every
//! assigned display.
//!
//! It runs separately from the operator app so that the projector keeps
//! showing the current slide even if the operator crashes. It takes
//! instructions only through the `protocol` crate, over the local socket
//! from `ipc` (ADR-0001). The operator starts it, and it closes when the
//! operator quits normally.
//!
//! ## Status
//!
//! Serves the protocol to the operator; shows slides on every
//! assigned display, in sync, following hotplug. Run with `--help` for the
//! troubleshooting options.
//!
//! ## Threads
//!
//! - **Window thread** (main): events, keys, GPU uploads, drawing frames
//!   and all state. Never lays out text and never waits on a socket.
//! - **slide-render**: draws slides into images ahead of time.
//! - **accept-clients**, plus a reader and a writer per client: the socket.
//! - **keep-awake**: holds the "don't sleep the display" request.

// Installed on Windows (release builds), no console window opens beside
// it (ADR-0017); debug builds keep theirs, for the log.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod cli;
mod displays;
mod gpu;
mod gstreamer_setup;
mod live_input;
mod server;
mod slides;
mod video;

use anyhow::Context;
use std::process::ExitCode;
use std::time::Instant;
use winit::event_loop::EventLoop;

/// The version this build reports: the one the packaging scripts built
/// it as (`OPENPRESENTER_VERSION`, ADR-0017), or `Cargo.toml`'s for a plain
/// `cargo build`.
pub(crate) const VERSION: &str = match option_env!("OPENPRESENTER_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

fn main() -> ExitCode {
    let launched = Instant::now();
    let action = match cli::parse(std::env::args_os().skip(1)) {
        Ok(action) => action,
        Err(error) => {
            eprintln!("error: {error}\n\nRun with --help for usage.");
            return ExitCode::from(2);
        }
    };

    let result = match action {
        cli::Action::Help => {
            print!("{}", cli::USAGE);
            Ok(())
        }
        cli::Action::Version => {
            println!("openpresenter-output {VERSION}");
            Ok(())
        }
        cli::Action::ListDisplays => list_displays(),
        cli::Action::Serve { debug } => serve(debug, launched),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error:#}");
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// `--list-displays`: needs an event loop to see the displays.
fn list_displays() -> anyhow::Result<()> {
    let event_loop = EventLoop::new().context("could not connect to the window system")?;
    let mut handler = crate::displays::list::ListDisplays::new();
    event_loop.run_app(&mut handler)?;
    handler.result
}

/// The normal mode: serve the operator until it says to shut down.
fn serve(debug: bool, launched: Instant) -> anyhow::Result<()> {
    // To stderr and this launch's log file (ADR-0016). `--debug` raises our
    // own crates to debug level; other crates (winit, wgpu) stay at
    // warnings, since their debug output is huge. Kept until serving ends,
    // when dropping it notes a normal end.
    let mut logging = logs::start(
        "output",
        VERSION,
        debug,
        &[env!("CARGO_CRATE_NAME"), "slide_render"],
    );

    let server = match ipc::Server::listen(&ipc::SocketName::for_current_user()) {
        Ok(server) => server,
        Err(ipc::IpcError::AlreadyRunning) => {
            // Not an error: the operator connects to the one already running.
            tracing::info!("an output engine is already running; exiting");
            return Ok(());
        }
        Err(error) => return Err(error).context("could not open the control socket"),
    };
    // The one output engine running: a crash from here on is this one's.
    logging.mark_running();
    // Fonts that came inside files (ADR-0002); read only when a slide
    // needs a font that isn't bundled.
    if let Ok(folder) = database::fonts_folder() {
        slide_render::set_added_fonts_folder(folder);
    }

    let mut builder = EventLoop::<app::UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // No app menu, so Cmd+Q can't close the output: closing it is the
        // operator's job (ADR-0001).
        builder.with_default_menu(false);
        // A helper of the operator: no Dock icon of its own, and starting
        // (or restarting after a crash) must not take keyboard focus away
        // from the operator window.
        builder
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false);
    }
    let event_loop = builder
        .build()
        .context("could not connect to the window system")?;
    let proxy = event_loop.create_proxy();

    let client_proxy = proxy.clone();
    server::start(server, move |event| {
        // Fails only if the event loop has closed; the client no longer
        // matters then.
        let _ = client_proxy.send_event(app::UserEvent::Client(event));
    })?;

    let mut app = app::App::new(debug, proxy, launched);
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
