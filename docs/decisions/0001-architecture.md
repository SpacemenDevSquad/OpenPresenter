# 0001 — Two programs, one protocol

- **Status:** Accepted

## Decision

**Goals from the owner:** speed over everything, on old hardware; native on macOS, Windows and Linux; any number of displays; video; no cloud; open source; a network remote possible later.

**Two processes.** The **operator** (`apps/operator`, Slint) is the window people use. The **output engine** (`apps/output`, winit + wgpu) draws to the displays. If the operator crashes, the slide stays up. It also avoids a conflict: Slint and our output windows both need winit's event loop, and winit allows one per process.

**One protocol.** They talk only through `crates/protocol`, over a local socket (`crates/ipc`, one per user, `interprocess`).

- Newline-separated JSON, one message per line: easy to debug, and ready for a web remote. No images cross it.
- Handshake: `Hello` with the app version (such as `0.15.0-alpha`), answered by `Welcome` with the whole state, or `Rejected` with the output engine's version. There is no separate protocol version: both programs come from one install, so they must be the same app version, and a difference means an old engine still running (after a crash or an update) or a broken install. The old engine quits and the operator starts its own; only if that one differs too does the operator say to reinstall OpenPresenter and quit. Engines from before this check (v0.14 and earlier) hang up instead of answering; after three hang-ups the operator asks the user to quit the old engine. The operator never retries at once, and the output waits a second before hanging up on a hello it can't read and logs such clients at most once a minute, so a mismatch can't become a busy loop.
- **Commands** say what to do, never "toggle", so a remote can safely resend one. **Events** go to every client.

**Who owns what.**

- The operator owns presentations, loads and edits them, and sends them to the output engine, which never opens files.
- The output engine is the single source of truth for what is live. The operator draws its UI from events.
- Loading a presentation shows nothing until a slide is chosen, so lyrics never flash up by accident.

**Lifetime.**

| What happens | Result |
|---|---|
| The operator quits normally | It sends `Shutdown`; the output closes |
| The operator crashes | The output keeps showing; a restarted operator reconnects and takes over |
| The output crashes | The operator restarts it within about a second, on the same slide |
| Esc, ⌘Q or a window close on an output window | Ignored: a stray key must not darken the projector |

**Stack.** Stable Rust (minimum 1.95, for Slint). Slint under its GPL-3.0-only option, so the operator as distributed is effectively GPL-3.0-only; the project is GPL-3.0-or-later. The `dialogs` crate gives the system's open and save dialogs, and messages with the app's logo: AppKit on macOS, Win32 on Windows (drawn in the app's theme), the desktop portal and a Slint dialog on Linux. It replaced `rfd`, which needed macOS 11. Library crates use `thiserror`, the programs `anyhow`. `cargo deny` enforces compatible licenses.

**Words.** A **deck** is any group of slides: a song, sermon notes, a PowerPoint. "Song" is used only where it means music.

## Why not

- **Tauri or Electron with React:** the owner requires native UI; web views cost memory.
- **iced, egui:** frequent breaking changes; harder to make friendly for volunteers.
- **One process:** one crash takes the projector down.
- **Binary messages:** smaller, but the messages are tiny and JSON can be read.
- **The operator sending drawn frames:** pictures across processes, and an output that needs the operator to look right.

## Watch out

- The output's only ways out are `Shutdown` or being killed. That is intended.
- The two programs ship side by side, from the same build.
