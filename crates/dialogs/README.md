# Dialogs

The system's own dialogs: a message with buttons, and choosing files or a folder to open or save. Each call waits for the answer. Linux has no system message box, so there the app draws its own.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what other crates can use, and its limits. |
| [`src/message.rs`](src/message.rs) | A message: its level, text and buttons, and which button was chosen. |
| [`src/files.rs`](src/files.rs) | The open and save dialog: its title, file types, folder and suggested name. |
| [`src/macos/mod.rs`](src/macos/mod.rs) | macOS: only what 10.15 has, and turning paths into URLs and back. |
| [`src/macos/alert.rs`](src/macos/alert.rs) | macOS: a message as an AppKit alert, with the app's icon or the caution triangle. |
| [`src/macos/panels.rs`](src/macos/panels.rs) | macOS: the open and save panels. |
| [`src/linux.rs`](src/linux.rs) | Linux: the desktop's open and save dialogs, through its file chooser portal. |
| [`src/win32/mod.rs`](src/win32/mod.rs) | Windows: starting COM, and the path of a picked file. |
| [`src/win32/files.rs`](src/win32/files.rs) | Windows: the open and save dialogs. |
| [`src/win32/look.rs`](src/win32/look.rs) | Windows: the colors and font of messages, given by the app to match its theme. |
| [`src/win32/message/mod.rs`](src/win32/message/mod.rs) | Windows: a message in a window of our own, or Windows' own message box if it can't be made. |
| [`src/win32/message/layout.rs`](src/win32/message/layout.rs) | Windows: where the icon, title, text and buttons go. |
| [`src/win32/message/window.rs`](src/win32/message/window.rs) | Windows: making the window and its controls, placing it, and waiting for a button. |
| [`src/win32/message/procedure.rs`](src/win32/message/procedure.rs) | Windows: what the window does with each message from Windows: painting, the pointer and the answer. |
| [`src/win32/message/drawing.rs`](src/win32/message/drawing.rs) | Windows: drawing the window, its icon and buttons with Direct2D. |
| [`src/win32/message/fonts.rs`](src/win32/message/fonts.rs) | Windows: the app's font, the text styles, and measuring and drawing text. |
| [`icons/warning.svg`](icons/warning.svg) | The warning and error icon on Windows: a triangle with the app's logo on its corner. The information icon is the logo itself, [`docs/assets/logo.svg`](../../docs/assets/logo.svg). |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
