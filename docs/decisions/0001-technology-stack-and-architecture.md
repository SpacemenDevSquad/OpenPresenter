# 0001 — Technology stack and two-process architecture

- **Status:** Accepted; the oldest macOS is 10.15 since ADR-0089
- **Date:** 2026-11-22
- **Phase:** 0

## Context

OpenPresenter replaces ProPresenter for churches. The owner's requirements:

- **Speed over everything.** Fast launch, no lag, smooth output, and it must run on old, weak hardware ("a potato"), Intel and Apple Silicon.
- **Native** on macOS 11+, Windows 10+ and Linux. No React, no web-based main UI.
- **Any number of outputs**, one per connected display (NDI later).
- **Video playback.**
- **No cloud.** The library stays on the user's disk.
- A **network remote** later, so the design must allow it from the start.
- **Open source**, non-profit, built by one developer, one step at a time.

## Decision

### Language: Rust (stable), one Cargo workspace

Fast, memory-safe, good cross-platform support. The workspace keeps each concern in its own crate.

### Two processes, one protocol

```
operator (Slint UI)  ⇄  protocol over local socket  ⇄  output engine (winit + wgpu)
                                    ⇡
                     network remote (future, same protocol)
```

- The **output engine** draws to the displays. The **operator app** is the UI. They are separate processes.
- They talk **only** through `crates/protocol` (`Command`s in, `Event`s out), over a local socket.
- If the operator crashes, the output keeps showing the current slide.
- A future network remote is just another client of the same protocol.
- Slint and our output windows both use winit, which allows one event loop per process. Separate processes avoid that conflict.

### Libraries

| Concern | Choice |
|---|---|
| Operator UI | **Slint** (GPL-3.0 option) |
| Output windows | **winit** + **wgpu** (Metal / DX12 / Vulkan / GL) |
| Text layout | **cosmic-text** |
| Slide drawing | **tiny-skia** (CPU), uploaded once as a GPU texture |
| Video (Phase 9) | **GStreamer** via `gstreamer-rs`, hardware decoding |
| Library | Plain files + **SQLite** (`rusqlite`, FTS5) |
| ProPresenter import | **prost** + MIT-licensed community `.proto` definitions |
| IPC | **interprocess** + **serde** |

### Rendering strategy: draw once, show many times

Each slide is drawn into an image a single time on the CPU, cached and uploaded as a texture. Showing a slide is one textured quad; a crossfade is two. The next slide is pre-drawn. The output renders on demand only, so idle cost is near zero. This keeps transitions smooth on weak integrated GPUs.

### Project setup

- **License:** GPL-3.0-or-later (required for Slint's free license; suits a non-profit).
- **Toolchain:** latest stable Rust via `rust-toolchain.toml`. Edition 2024; minimum Rust 1.85.
- **Quality gates in CI:** rustfmt, clippy with `-D warnings`, tests on Linux/Windows/macOS, a macOS Intel build, rustdoc with `-D warnings`, `cargo-deny` for licenses and advisories.

## Alternatives considered

| Option | Why not |
|---|---|
| Tauri / Electron + React | Owner requires native UI and dislikes React; web views cost memory and make live previews clumsy. |
| iced (UI) | Good and MIT-licensed, but pre-1.0 with frequent breaking API changes — costly for a solo developer. |
| egui (UI) | Immediate-mode; fine for tools but harder to make polished and volunteer-friendly. |
| Vello for drawing | GPU compute-heavy; the wrong bet for weak integrated graphics. |
| Single process | One crash takes the projector down; winit event-loop conflict with Slint. |
| FFmpeg (`ffmpeg-next`) for video | Simpler playback, but weaker for live input, NDI and DeckLink later. |
| Cloud or database-only library | Against requirements; plain files are portable and easy to back up. |

## Consequences

- Two binaries to build and package, plus a small IPC layer to maintain.
- Networking later needs no architectural change.
- GStreamer must be bundled in installers (Phase 10). It is only needed from Phase 9, so early development stays simple.
- The project is GPL-3.0; all dependencies must be GPL-compatible (enforced by `cargo-deny`).
- On Linux Wayland, output windows use fullscreen-on-display requests, since apps can't position their own windows.
