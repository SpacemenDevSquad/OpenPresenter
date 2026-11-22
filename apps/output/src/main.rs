//! # OpenPresenter output engine
//!
//! The process that puts content on screens: a fullscreen window on a
//! chosen display.
//!
//! It runs separately from the operator app so that the projector keeps
//! showing the current slide even if the operator UI crashes. From Phase 3
//! it takes instructions only through the `protocol` crate.
//!
//! ## Status
//!
//! Phase 1: loads slides from a text file and is controlled from its own
//! keyboard. Run with `--help` for usage.
//!
//! ## Threads
//!
//! - **Window thread** (main): events, keys, GPU uploads and drawing frames.
//!   Never lays out text.
//! - **slide-render**: draws slides into images ahead of time.
//! - **keep-awake**: holds the "don't sleep the display" request.

mod app;
mod cli;
mod commands;
mod config;
mod displays;
mod frame_stats;
mod gpu;
#[cfg(target_os = "macos")]
mod macos;
mod prerender;
mod show;

use anyhow::Context;
use std::process::ExitCode;
use std::time::Instant;
use winit::event_loop::EventLoop;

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
            println!("openpresenter-output {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        cli::Action::ListDisplays => run_job(commands::Job::ListDisplays),
        cli::Action::Assign { screen, display } => {
            run_job(commands::Job::Assign { screen, display })
        }
        cli::Action::Unassign { display } => run_job(commands::Job::Unassign { display }),
        cli::Action::Show(options) => show(options, launched),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Runs a command that does one job and exits (it needs an event loop to
/// see the displays).
fn run_job(job: commands::Job) -> anyhow::Result<()> {
    let event_loop = EventLoop::new().context("could not connect to the window system")?;
    let mut handler = commands::RunJob::new(job);
    event_loop.run_app(&mut handler)?;
    handler.result
}

/// Logs to stderr. `--debug` raises our own crates to debug level; other
/// crates (winit, wgpu) stay at warnings, since their debug output is huge.
fn init_logging(debug: bool) {
    use tracing_subscriber::filter::Targets;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let own_level = if debug {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };
    let filter = Targets::new()
        .with_target(env!("CARGO_CRATE_NAME"), own_level)
        .with_target("slide_render", own_level)
        .with_default(tracing::Level::WARN);
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .with(filter)
        .init();
}

fn show(options: cli::ShowOptions, launched: Instant) -> anyhow::Result<()> {
    init_logging(options.debug);

    let text = std::fs::read_to_string(&options.file)
        .with_context(|| format!("could not read {}", options.file.display()))?;
    let slides = model::slides_from_text(&text);
    if slides.is_empty() {
        anyhow::bail!("{} has no slides (it is empty)", options.file.display());
    }
    tracing::info!(
        file = %options.file.display(),
        slides = slides.len(),
        "loaded slides"
    );

    let event_loop = EventLoop::<app::UserEvent>::with_user_event()
        .build()
        .context("could not connect to the window system")?;
    let proxy = event_loop.create_proxy();
    let mut app = app::App::new(options, slides, proxy, launched);
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
