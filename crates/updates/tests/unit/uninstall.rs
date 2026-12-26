use crate::uninstall::REMOVE_SCRIPT;

/// The helper, run for real on files in a test folder: once the process
/// has ended it deletes what it is given and the app, removes a folder
/// only if it is empty, and leaves everything else.
#[test]
fn the_helper_removes_only_what_it_is_given_once_the_process_ends() {
    let folder = std::env::temp_dir().join(format!("op-uninstall-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let app = folder.join("Open Presenter.app");
    let settings = folder.join("Peter's Settings");
    let library = folder.join("Library");
    let documents = folder.join("Documents");
    for made in [&app, &settings, &library, &documents] {
        std::fs::create_dir_all(made).expect("made");
    }
    std::fs::write(settings.join("library.db"), "songs").expect("written");
    std::fs::write(library.join("openpresenter.db"), "songs").expect("written");
    std::fs::write(documents.join("openpresenter.db"), "songs").expect("written");
    std::fs::write(documents.join("letter.txt"), "mine").expect("written");
    // Collected on its own thread as soon as it ends, as OpenPresenter's
    // parent does: a process nobody has collected still answers `kill -0`.
    let mut waiting = std::process::Command::new("sleep")
        .arg("1")
        .spawn()
        .expect("sleeps");
    let pid = waiting.id();
    let collector = std::thread::spawn(move || waiting.wait());
    let status = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(REMOVE_SCRIPT)
        .arg("test")
        .arg(pid.to_string())
        .arg(&app)
        .arg("no-such-engine")
        .arg("3")
        .arg(&settings)
        .arg(library.join("openpresenter.db"))
        .arg(documents.join("openpresenter.db"))
        .arg(&library)
        .arg(&documents)
        .status()
        .expect("runs");
    let _ = collector.join();
    assert!(status.success());
    assert!(!app.exists(), "the app is gone");
    assert!(
        !settings.exists(),
        "a folder to remove goes with what's in it"
    );
    assert!(!library.exists(), "an emptied folder goes too");
    assert!(!documents.join("openpresenter.db").exists());
    assert!(documents.join("letter.txt").exists(), "other files stay");
    let _ = std::fs::remove_dir_all(&folder);
}
