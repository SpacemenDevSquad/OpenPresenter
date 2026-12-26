# Dialogs

The system's own dialogs: a message with buttons, and choosing files or a folder to open or save. Each call waits for the answer.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what other crates can use, and its limits. |
| [`src/message.rs`](src/message.rs) | A message: its level, text and buttons, and which button was chosen. |
| [`src/files.rs`](src/files.rs) | The open and save dialog: its title, file types, folder and suggested name. |
| [`src/macos/mod.rs`](src/macos/mod.rs) | macOS: only what 10.15 has, and turning paths into URLs and back. |
| [`src/macos/alert.rs`](src/macos/alert.rs) | macOS: a message as an AppKit alert, with the app's icon or the caution triangle. |
| [`src/macos/panels.rs`](src/macos/panels.rs) | macOS: the open and save panels. |
| [`src/win32/mod.rs`](src/win32/mod.rs) | Windows: starting COM, and the path of a picked file. |
| [`src/win32/files.rs`](src/win32/files.rs) | Windows: the open and save dialogs. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
