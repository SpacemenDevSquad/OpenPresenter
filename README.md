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

Nothing is shown on a projector until you add a display in **Settings → Connections → Displays**. `./target/release/openpresenter-output --list-displays` lists the displays; the output engine's log is `openpresenter-output.log` in the temporary folder.

## Building the installers

You can build the same installers that are attached to OpenPresenter's releases. Each system builds its own; the files land in `dist/`. Replace `1.0.0` with the version you are building. Details (what goes in, signing the macOS app, publishing a release) are in [`packaging/README.md`](packaging/README.md).

**macOS** (`OpenPresenter-1.0.0-macOS-AppleSilicon.dmg` and `OpenPresenter-1.0.0-macOS-Intel.dmg`, one app for each kind of Mac), on macOS 14 or later:

1. Install Rust and the Mac targets: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
2. Install the tools: `brew install pkgconf librsvg`.
3. Run `packaging/macos/build-app.sh 1.0.0` for both apps, or add `apple-silicon` or `intel` for one. The first run downloads the official GStreamer for macOS, and dmgbuild (which lays out the disk image), into `~/Library/Caches/OpenPresenter`; nothing is installed on your Mac. Unsigned unless you set the signing details described in `packaging/README.md`.

**Windows** (`OpenPresenter-1.0.0-Windows-Setup.exe`), on 64-bit Windows 10 or 11:

1. Install Rust with the MSVC toolchain (rustup's default on Windows, with Visual Studio Build Tools' "Desktop development with C++").
2. Install the **official GStreamer** for Windows (MSVC 64-bit): both the **runtime** and the **development** installer, choosing **Complete**.
3. Install [Python 3](https://www.python.org), [Inno Setup 6](https://jrsoftware.org/isinfo.php) and pkg-config (for example `choco install pkgconfiglite`).
4. In PowerShell, point the build at GStreamer (adjust the folder if it was installed elsewhere):

   ```powershell
   $gst = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
   $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig"
   $env:PATH = "$gst\bin;$env:PATH"
   ```
5. Run `pwsh packaging\windows\build-installer.ps1 -Version 1.0.0`.

**Linux** (`OpenPresenter-1.0.0-Linux-x86_64.AppImage`), on 64-bit Ubuntu 22.04 (the AppImage runs on that and newer systems; build on the oldest you want to support):

1. Install Rust.
2. Install GStreamer and the tools:

   ```sh
   sudo apt-get install libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
       gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
       gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x librsvg2-bin curl
   ```
3. Run `packaging/linux/build-appimage.sh 1.0.0`.

Or, from any computer with [Docker](https://www.docker.com) (a Mac too), run `packaging/linux/build-in-docker.sh 1.0.0`, which does all of the above in an Ubuntu 22.04 container. On an Apple Silicon Mac it's slow (the first build takes about an hour); turning on Docker Desktop's **Use Rosetta for x86_64/amd64 emulation** helps.

## Checks (same as CI)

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
