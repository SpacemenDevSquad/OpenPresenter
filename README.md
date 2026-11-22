<div align="center">

<img src="docs/assets/logo.svg" width="112" alt="OpenPresenter logo">

# OpenPresenter

**A fast, free, open-source presentation app for churches.**

[![CI](https://github.com/SpacemenDevSquad/OpenPresenter/actions/workflows/ci.yml/badge.svg)](https://github.com/SpacemenDevSquad/OpenPresenter/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)
![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)

</div>

---

OpenPresenter puts song lyrics, scripture, images and video on projectors and screens during worship services. It is built to replace ProPresenter: it launches fast, stays responsive, and runs well on old hardware.

> **Status: pre-alpha.** The output engine can show slides from a text file on any number of displays (Phases 1–2). There is no operator window yet. See [`development_plan.md`](docs/development_plan.md) for where the project is and what comes next.

---

## Why OpenPresenter exists

Most churches use ProPresenter. It is powerful, but:

- **It is slow.** It takes a long time to launch and still lags once it is open.
- **It moved to cloud saving.** Every change syncs to the cloud, which makes startup worse and ties your library to someone else's servers.
- **It is expensive** and gets more complicated with every release.

The open-source alternatives are much less developed. OpenPresenter aims to do the core job well: get words onto a screen smoothly and reliably, on whatever computer the church already owns.

## Principles

1. **Speed over everything.** The app should launch in under a second and never stutter on screen. It has to run well on a ten-year-old laptop with integrated graphics.
2. **Your library is yours.** Songs are plain files on your own disk. There is no cloud sync, no account and no telemetry.
3. **Reliability during a service.** The projector output runs in its own process. If the editor crashes, the slide on screen stays up.
4. **Simple to operate.** A volunteer who has never used it should be able to run a service.
5. **Built one step at a time.** Small, finished, tested milestones. No half-built features.

## Platforms

| Platform | Minimum version | Notes |
|---|---|---|
| macOS | 11 Big Sur | Intel and Apple Silicon (universal binary) |
| Windows | 10 | x86_64 |
| Linux | Recent distros | X11 and Wayland. On Wayland, outputs use fullscreen-on-display requests. |

## What it will do

The full list is in [`features.md`](docs/features.md). In short:

- Show lyric slides on any number of displays, with smooth transitions
- Play video and show image backgrounds behind text
- Keep a searchable song library on disk
- Build a service order (playlist) for each week
- Import from **ProPresenter 7** and **CCLI SongSelect** files
- Later: a network remote, stage display, NDI output and lighting triggers

## How it's built

OpenPresenter is written in **Rust** and runs natively, with no web views or Electron.

| Layer | Technology |
|---|---|
| Operator UI | [Slint](https://slint.dev) |
| Output windows | [winit](https://github.com/rust-windowing/winit) + [wgpu](https://wgpu.rs) (Metal / DX12 / Vulkan / GL) |
| Text layout | [cosmic-text](https://github.com/pop-os/cosmic-text) |
| Slide drawing | [tiny-skia](https://github.com/linebender/tiny-skia) |
| Video | [GStreamer](https://gstreamer.freedesktop.org) via `gstreamer-rs`, with hardware decoding |
| Library | Plain files + SQLite index (`rusqlite`) |
| ProPresenter import | `prost` + community reverse-engineered `.proto` definitions |

### Architecture

```
┌─────────────────┐   Commands / Events    ┌──────────────────────┐
│  Operator app   │ ─────────────────────▶ │   Output engine      │
│  (Slint UI)     │ ◀───────────────────── │   (winit + wgpu)     │
└─────────────────┘   local socket         │  one window per      │
        ▲                                  │  display             │
        │  same protocol (future)          └──────────────────────┘
┌─────────────────┐
│ Network remote  │
└─────────────────┘
```

- **Two processes.** The *operator app* is where you build and run the show. The *output engine* draws to the projectors. They talk through one small, versioned protocol (`crates/protocol`).
- **Draw once, show many times.** Each slide is drawn into an image a single time, cached and uploaded to the GPU. Changing slides or crossfading costs almost nothing, even on weak hardware.
- **Render on demand.** When nothing on screen is changing, the app uses close to zero CPU and GPU.

### Repository layout

```
crates/
  protocol/             Command & Event types shared by every process
  model/                Songs, slides, arrangements, themes (pure data)
  slide-render/         Slide → image
  library/              Song files on disk + SQLite index
  import-propresenter/  ProPresenter 7 importer       (Phase 6)
  import-songselect/    SongSelect file importer       (Phase 7)
apps/
  output/               Output engine  → binary: openpresenter-output
  operator/             Operator UI    → binary: openpresenter
docs/
  decisions/            Architecture Decision Records (ADRs)
  assets/               Logo and images
.github/                CI workflow, issue & PR templates
```

## Building

1. Install Rust with [rustup](https://rustup.rs). The right toolchain is picked automatically from `rust-toolchain.toml`.
2. Build and run:

```sh
cargo build --release
cargo run --release -p output -- --list-displays                   # see the displays
cargo run --release -p output -- --assign Audience "SHARP DLP PJ"  # choose where to show
cargo run --release -p output -- docs/samples/amazing-grace.txt   # show slides
```

**Nothing is shown until you choose a display.** Displays are put on named *screens* (such as "Audience") with `--assign <screen> <display>`, using the display's number or name from `--list-displays`. Assignments are saved in `displays.toml` in your settings folder (`--list-displays` prints where), and you can also edit that file by hand. `--unassign <display>` removes one. For a one-off run without saving anything, use `--display <display>`, repeated for several displays.

The output goes fullscreen on every assigned display, and all of them show the same slide with fades in sync. If an assigned display is unplugged, its output closes; when it is plugged back in, or newly assigned while running, the output comes back within a second.

| Key | Action |
|---|---|
| →, Space or Page Down | Next slide |
| ← or Page Up | Previous slide |
| `C` | Clear the text (press again to bring it back) |
| `B` or `.` | Black screen (press again to bring it back) |
| `Esc` | Quit |

Presentation clickers work too: most send Page Down / Page Up, and their "blank screen" button sends `.` or `B`.

Other options: `--fade-ms N` sets the crossfade length (0 = cut, default 500) and `--debug` shows frame times on screen. Run with `--help` for details.

A slide file is plain text, and a blank line starts a new slide. The operator app (`cargo run -p operator`) is still a placeholder until Phase 3. GStreamer will only be needed starting with the video phase; setup instructions will be added then.

### Checks (same as CI)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check        # needs: cargo install cargo-deny
```

## Contributing

Read [`CONTRIBUTING.md`](docs/CONTRIBUTING.md) and [`CLAUDE.md`](docs/CLAUDE.md) first. It holds the development rules for this project, whether you are a person or an AI assistant: code style, testing, documentation and the one-step-at-a-time workflow. The current phase is in [`development_plan.md`](docs/development_plan.md). Please only work on that phase.

## License

OpenPresenter is free software under the **GNU General Public License v3.0** (GPL-3.0-or-later). It is a non-profit project.

*OpenPresenter is not affiliated with Renewed Vision (ProPresenter) or CCLI (SongSelect). Those names are used only to describe compatibility.*
