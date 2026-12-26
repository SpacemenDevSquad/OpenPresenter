# Updates

Looks for a newer OpenPresenter, downloads it and installs it. It only goes online when the user turns on update checks or asks for one, and it only accepts downloads signed by the developer.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: how an update works, and what other crates can use. |
| [`src/source.rs`](src/source.rs) | Where updates come from, and the public key they are checked with. |
| [`src/checking.rs`](src/checking.rs) | Reads the signed list of versions, and tells whether there is a newer one. |
| [`src/downloading.rs`](src/downloading.rs) | Downloads an update, and keeps it only if its signature is right. |
| [`src/version.rs`](src/version.rs) | Compares version numbers. |
| [`src/install.rs`](src/install.rs) | Gets an update ready, and installs it once OpenPresenter has closed. |
| [`src/install/macos.rs`](src/install/macos.rs) | Checks and replaces the app on macOS. |
| [`src/install/linux.rs`](src/install/linux.rs) | Replaces the AppImage on Linux. |
| [`src/install/windows.rs`](src/install/windows.rs) | Runs the installer quietly on Windows. |
| [`src/uninstall.rs`](src/uninstall.rs) | Finds the installed copy, and removes it and the files it is given once OpenPresenter has closed. |
| [`src/uninstall/macos.rs`](src/uninstall/macos.rs) | Deletes the app on macOS. |
| [`src/uninstall/linux.rs`](src/uninstall/linux.rs) | Deletes the AppImage on Linux. |
| [`src/uninstall/windows.rs`](src/uninstall/windows.rs) | Runs the installer's uninstaller on Windows. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
| [`tests/fixtures/`](tests/fixtures/) | Small made-up files that the tests read. |
| [`update-key.pub`](update-key.pub) | The developer's public key. Updates must be signed with the secret key that matches it. |
