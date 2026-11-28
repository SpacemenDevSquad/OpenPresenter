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

OpenPresenter puts song lyrics, scripture, pictures and video on projectors and screens during worship services. It is built to replace ProPresenter: it launches fast, stays responsive, and runs well on old hardware.

> **Status: pre-alpha** (Phases 1–11 done). What it does now and what is planned is in [`features.md`](docs/features.md); where the project is, in [`development_plan.md`](docs/development_plan.md).

**Download OpenPresenter only from [openpresenter.org](https://openpresenter.org) or this repository's [Releases](https://github.com/SpacemenDevSquad/OpenPresenter/releases).** Copies from anywhere else may have been changed; see [Verifying a download](#verifying-a-download).

## Why

ProPresenter, which most churches use, is slow to start and to use, saves to the cloud, and is expensive. The open-source alternatives are much less developed. OpenPresenter aims to do the core job well, on whatever computer the church already owns:

1. **Speed over everything:** under a second to launch, never a stutter on screen, even on a ten-year-old laptop.
2. **Your library is yours:** stored on your computer, exportable any time; no cloud, account or telemetry.
3. **Reliable during a service:** the projector output runs in its own process, so the slide stays up if the editor crashes.
4. **Simple to operate:** a volunteer who has never used it can run a service.

## Platforms

| Platform | Minimum | Notes |
|---|---|---|
| macOS | 10.15 Catalina (Intel), 11 Big Sur (Apple Silicon) | One app for each |
| Windows | 10 | 64-bit |
| Linux | Recent distributions | X11 and Wayland |

## How it's built

Native **Rust**, with no web views or Electron: [Slint](https://slint.dev) for the operator window, [winit](https://github.com/rust-windowing/winit) and [wgpu](https://wgpu.rs) for the output windows, [GStreamer](https://gstreamer.freedesktop.org) for video and sound, and SQLite for the library (the full list is in **Settings → Credits**). Two programs talk through one small, versioned protocol: the **operator** (`apps/operator`), where you build and run the show, and the **output engine** (`apps/output`), which draws to the screens. Each slide is drawn into an image once and shown from the graphics card, so changing slides costs almost nothing, and nothing is redrawn while nothing changes. Design decisions are recorded in [`docs/decisions`](docs/decisions).

## Building

1. Install Rust with [rustup](https://rustup.rs) (the toolchain is picked from `rust-toolchain.toml`). On **Linux**, also `sudo apt install libfontconfig1-dev`.
2. Install **GStreamer**:
   - **macOS:** `brew install gstreamer`, or the official universal runtime and development packages from [gstreamer.freedesktop.org](https://gstreamer.freedesktop.org/download/).
   - **Windows:** the official MSVC 64-bit runtime and development installers, a `pkg-config` (for example `choco install pkgconfiglite`), `PKG_CONFIG_PATH` set to GStreamer's `lib\pkgconfig`, and its `bin` folder on `PATH`.
   - **Linux:** `sudo apt install libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-plugins-good`.
3. Build everything (the operator starts the output engine from the same folder) and start it:

```sh
cargo build --release
./target/release/openpresenter
```

Nothing is shown on a projector until you add a display in **Settings → Connections → Displays**. `./target/release/openpresenter-output --list-displays` lists the displays; logs (and crash logs) are in **Settings → Configuration → Logging → Open Logs Folder**.

To build the installers for macOS, Windows and Linux yourself, see [`packaging/README.md`](packaging/README.md).

## Checks (same as CI)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

`cargo deny` is installed with `cargo install cargo-deny`.

## Verifying a download

Each release has a `SHA256SUMS.txt` file listing a checksum, a fingerprint of each download's exact contents. If one byte of a file changes, its checksum changes completely. To check a download, put `SHA256SUMS.txt` in the same folder as it and run, in that folder:

- **macOS:** `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`
- **Linux:** `sha256sum -c SHA256SUMS.txt --ignore-missing`
- **Windows** (PowerShell): `Get-FileHash .\OpenPresenter-1.0.0-Windows-Setup.exe`, then compare the long code it prints with the file's line in `SHA256SUMS.txt`.

`OK` (or matching codes) means the file is exactly the one that was published. Anything else: delete it and download it again from [openpresenter.org](https://openpresenter.org).

On a Mac, the app also carries its developer's signature: `spctl -a -vv /Applications/OpenPresenter.app` should say `accepted` and `source=Notarized Developer ID`.

## Contributing

Read [`CONTRIBUTING.md`](docs/CONTRIBUTING.md) and [`CLAUDE.md`](docs/CLAUDE.md) first. It holds the development rules for this project, whether you are a person or an AI assistant: code style, testing, documentation and the one-step-at-a-time workflow. The current phase is in [`development_plan.md`](docs/development_plan.md). Please only work on that phase.

## License

OpenPresenter is free software under the **GNU General Public License v3.0** (GPL-3.0-or-later). It is a non-profit project.

*OpenPresenter is not affiliated with Renewed Vision (ProPresenter) or CCLI (SongSelect). Those names are used only to describe compatibility.*
