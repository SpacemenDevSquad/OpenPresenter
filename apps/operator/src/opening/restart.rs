//! OpenPresenter closing and opening again on its own, after the library
//! moved or a backup was restored (ADR-0004).
//!
//! The old copy starts the new one as the last thing it does; the new one
//! waits until the old one is gone.

use std::process::Command;
use std::time::{Duration, Instant};

/// The option the new copy is started with.
pub(crate) const RESTARTED: &str = "--restarted";

/// The longest wait for a program to close.
const CLOSING_TIME: Duration = Duration::from_secs(15);

/// Starts OpenPresenter again. Call it just before ending.
pub(crate) fn start_again(debug: bool) -> std::io::Result<()> {
    let mut command = program()?;
    command.arg(RESTARTED);
    if debug {
        command.arg("--debug");
    }
    command.spawn().map(|_| ())
}

/// The installed app is opened the way the Finder does.
#[cfg(target_os = "macos")]
fn program() -> std::io::Result<Command> {
    let program = std::env::current_exe()?;
    let app = program
        .ancestors()
        .find(|folder| folder.extension().is_some_and(|ending| ending == "app"));
    Ok(match app {
        Some(app) => {
            let mut command = Command::new("open");
            // `-n`: a new copy, though this one is still listed.
            command.arg("-n").arg(app).arg("--args");
            command
        }
        None => Command::new(program),
    })
}

/// An AppImage's program is gone once it ends: the file itself is started.
#[cfg(all(unix, not(target_os = "macos")))]
fn program() -> std::io::Result<Command> {
    use std::os::unix::process::CommandExt;
    let program = match std::env::var_os("APPIMAGE") {
        Some(file) => file.into(),
        None => std::env::current_exe()?,
    };
    let mut command = Command::new(program);
    // Its own group: it isn't closed along with this copy.
    command.process_group(0);
    Ok(command)
}

#[cfg(windows)]
fn program() -> std::io::Result<Command> {
    std::env::current_exe().map(Command::new)
}

/// In the new copy: waits until the old one has closed.
pub(crate) fn wait_for_previous() {
    wait_until_closed(&ipc::SocketName::for_operator());
}

/// Waits until the output engine has closed. False if it is still open.
pub(crate) fn wait_for_output() -> bool {
    wait_until_closed(&ipc::SocketName::for_current_user())
}

/// Waits until nothing answers at `socket`: it lasts as long as its
/// program.
fn wait_until_closed(socket: &ipc::SocketName) -> bool {
    let started = Instant::now();
    while ipc::connect(socket).is_ok() {
        if started.elapsed() > CLOSING_TIME {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

#[cfg(test)]
#[path = "../../tests/unit/opening/restart.rs"]
mod tests;
