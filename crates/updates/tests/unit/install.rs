use crate::install::{SWAP_SCRIPT, quoted};
use std::path::Path;

/// The helper, run for real on files in a test folder: it waits for a
/// process to end, then swaps the new copy in and runs the start
/// command.
#[test]
fn the_helper_swaps_the_new_copy_in_once_the_process_ends() {
    let folder = std::env::temp_dir().join(format!("op-update-swap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Old.app")).expect("made");
    std::fs::create_dir_all(folder.join("New.app")).expect("made");
    std::fs::write(folder.join("Old.app/version"), "old").expect("written");
    std::fs::write(folder.join("New.app/version"), "new").expect("written");
    // Collected on its own thread as soon as it ends, as OpenPresenter's
    // parent (Finder, the Dock, a terminal) does: a process nobody has
    // collected still answers `kill -0`.
    let mut waiting = std::process::Command::new("sleep")
        .arg("1")
        .spawn()
        .expect("sleeps");
    let pid = waiting.id();
    let collector = std::thread::spawn(move || waiting.wait());
    let started = folder.join("started");
    let status = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(SWAP_SCRIPT)
        .arg("test")
        .arg(pid.to_string())
        .arg(folder.join("Old.app"))
        .arg(folder.join("New.app"))
        .arg(format!("touch {}", quoted(&started)))
        .status()
        .expect("runs");
    let _ = collector.join();
    assert!(status.success());
    assert_eq!(
        std::fs::read_to_string(folder.join("Old.app/version")).expect("there"),
        "new"
    );
    assert!(!folder.join("New.app").exists());
    assert!(started.exists(), "the start command ran");
    let leftovers = std::fs::read_dir(&folder).expect("reads").count();
    assert_eq!(leftovers, 2, "only the app and the marker are left");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn quoting_survives_apostrophes() {
    assert_eq!(quoted(Path::new("/a/Peter's.app")), r"'/a/Peter'\''s.app'");
}
