# 0005 — Protocol, local socket and the operator app

- **Status:** Accepted; parts changed by [ADR-0007](0007-safe-display-adding.md) (how displays are added and removed)
- **Date:** 2026-11-22
- **Phase:** 3

## Context

Phase 3 splits OpenPresenter into the two processes ADR-0001 planned: the **operator** (the window the volunteer uses) and the **output engine** (the projector windows). They talk only through `crates/protocol`. The output must survive an operator crash, and a future network remote must be able to use the same protocol.

The project owner decided:

- The operator loads presentations and sends them to the output. Later the operator is also where slides are created and edited, including images and video. The output never opens files.
- Quitting the operator normally also closes the output. If the operator **crashes**, the output keeps the current slide up until the operator restarts and reconnects.
- If the **output** crashes, the operator restarts it automatically and restores the live slide.
- `Esc` no longer quits the output. Its other keys keep working and are forwarded like operator commands.
- Approved dependencies: `slint` (operator UI), `interprocess` (local socket), `serde_json` (message encoding) and `rfd` (native open/save dialogs).

## Decision

### Crates

| Crate | Job |
|---|---|
| `protocol` | Message types (`Command`, `Event`, handshake) and `PROTOCOL_VERSION`. Encoding and decoding of one message per line. No I/O. |
| `ipc` (new) | The local socket shared by both apps: socket name, listening, connecting, reading and writing lines. Used by both apps so the transport is written once. |
| `apps/output` | Serves the protocol and is the single source of truth for the live state. |
| `apps/operator` | Slint UI. Owns presentations and sends commands. |

ADR-0001's rule that sockets live in the apps is relaxed: the socket code lives in `ipc`, which only the two apps depend on. `protocol` itself still does no I/O.

### Wire format

- **Newline-separated JSON**, one message per line, through `serde_json`. Easy to read when debugging, and easy for a future web remote. Messages are small (no images are sent), so JSON's size doesn't matter.
- **Handshake:** the client's first message is `Hello { protocol_version, client }`. The output answers `Welcome { protocol_version, presentation, live, displays }` if the versions match exactly, or `Rejected { reason, server_version }` and then closes the connection.
- **Commands** (client → output) say what to do, never "toggle": `LoadPresentation`, `GoToSlide`, `Next`, `Previous`, `SetClear { on }`, `SetBlack { on }`, `AssignDisplay`, `Shutdown`. Commands that set state are safe to repeat, which suits a remote that may resend.
- **Events** (output → every client): `PresentationChanged`, `LiveChanged`, `DisplaysChanged`. Every connected client receives every event, so several clients (later, remotes) stay in sync.
- Any change to a message bumps `PROTOCOL_VERSION`.

### Socket

- A local socket named per user, so two users on one machine don't collide. It's a namespaced socket where the OS supports one (Linux, Windows), and a socket file in the per-user temporary folder on macOS.
- Only one output engine per user: a second one sees the name in use and exits.

### Processes

- The operator starts the output engine from the same folder as its own executable (`openpresenter-output`), then connects. If the output is already running (for example the operator crashed and was restarted), it simply connects and shows the live state from the `Welcome`.
- **Normal quit:** the operator sends `Shutdown`, and the output closes.
- **Operator crash:** the socket closes without `Shutdown`, and the output keeps running and showing.
- **Output crash:** the operator notices the connection dropped, restarts the output within about a second, and sends the presentation and the live slide again.
- The output engine's own command line shrinks to `--list-displays`, `--debug` and `--help`. Display assignment moves to the operator's Settings tab, sent with `AssignDisplay`. The output still owns `displays.toml` (ADR-0004).

### Live state

- The output is the single source of truth. The operator sends commands and draws its UI from events, so keys pressed on an output window show up in the operator too.
- **Loading a presentation puts nothing on screen.** Nothing is live until a slide is chosen (click, or a next key, which starts at the first slide). This avoids lyrics flashing up the moment a file is opened.

### Operator UI

- **Slint**, under its **GPL-3.0-only** option. OpenPresenter is GPL-3.0-or-later, and combining the two is allowed, but the operator binary as distributed is then effectively GPL-3.0-only. `GPL-3.0-only` is added to `deny.toml`'s allowed licenses.
- **`rfd`** for the native open and save dialogs. On Linux it uses the xdg-desktop-portal backend (D-Bus), so there's no GTK build dependency.
- The operator draws its own slide previews with `slide-render`, on a background thread, once per slide. No images cross the socket.
- Three tabs: **Show**, **Edit** (placeholder, Phase 4) and **Settings** (right sidebar of categories, starting with **Displays**). The owner asked for the placeholder areas ("Edit", and "Macros — coming soon") on purpose, so the layout is settled early.

### Minimum Rust version: 1.95

Slint 1.19 needs Rust 1.95 and `rfd` 0.18 needs 1.92, so the workspace `rust-version` goes from 1.89 to **1.95**.

## Alternatives considered

| Option | Why not |
|---|---|
| Binary messages (postcard, bincode) | Smaller, but messages are tiny and readable JSON helps debugging and a future web remote. |
| Socket code copied into both apps | The same code twice, which would drift apart. |
| The operator draws everything, output only receives frames | Sends images across processes, and the output would depend on the operator to look right. |
| Toggle commands (`ToggleBlack`) | Not safe to repeat. A remote resending a message would flip the state back. |
| Showing slide 1 as soon as a file opens | Risk of lyrics appearing on the projector by accident. |
| A home-made file dialog in Slint | Worse than the native dialogs people know. |

## Consequences

- There are now two binaries that must be shipped side by side (Phase 10 packaging).
- `cargo run -p operator` needs the output binary built too. The README says to build the whole workspace first.
- Every protocol change needs a version bump, and old and new apps refuse each other with a clear message.
- The output keeps running with no client connected. Its only way out is `Shutdown` or killing the process, which is intended: a projector must not go dark because of a key press.
