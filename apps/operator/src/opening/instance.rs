//! One operator per user (ADR-0019). On Windows and Linux, double-clicking
//! a file starts a new copy of OpenPresenter with the file's path; if one is
//! running already, the new copy hands the path over on the operator's own
//! socket (`ipc::SocketName::for_operator`) and quits, and the running one
//! opens it. (macOS sends files to the running app itself, `macos.rs`; this
//! also covers a second copy started from a terminal.)

use std::path::PathBuf;

/// Gives `files` to an operator already running for this user. True if one
/// took them (this copy should then quit); false if none is running.
pub fn hand_over(files: &[PathBuf]) -> bool {
    let Ok((_reader, mut writer)) = ipc::connect(&ipc::SocketName::for_operator()) else {
        return false;
    };
    let paths: Vec<String> = files
        .iter()
        .map(|file| {
            std::path::absolute(file)
                .unwrap_or_else(|_| file.clone())
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    writer.write(&paths).is_ok()
}

/// Listens for later copies' files on a thread of its own.
pub fn listen() {
    let server = match ipc::Server::listen(&ipc::SocketName::for_operator()) {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, "files opened while running won't reach this copy");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("operator-instance".into())
        .spawn(move || {
            loop {
                let Ok((mut reader, _writer)) = server.accept() else {
                    // Don't spin if the socket keeps failing.
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    continue;
                };
                match reader.read::<Vec<String>>() {
                    Ok(Some(paths)) => {
                        crate::opening::opened_files::arrived(
                            paths.into_iter().map(PathBuf::from).collect(),
                        );
                    }
                    Ok(None) => {}
                    Err(error) => tracing::warn!(%error, "a second copy sent something unreadable"),
                }
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't listen for files opened while running");
    }
}
