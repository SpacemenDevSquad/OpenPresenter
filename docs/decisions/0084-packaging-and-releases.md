# 0084 — Packaging and release builds

- **Status:** Accepted; the release workflow is replaced by building by hand (ADR-0085); the universal macOS app by two apps (ADR-0086)
- **Date:** 2026-11-27
- **Phase:** 12

## Context

Phase 12 makes OpenPresenter something people install. The owner chose a signed and notarized universal macOS app in a `.dmg` (with their Apple Developer account), an installer `.exe` for Windows made with Inno Setup, and an AppImage for Linux. They want GitHub Actions to build all three when a release or pre-release tag is pushed, and publish them for people to download. ADR-0037 set the size rule: bundle only the GStreamer that is used (the goal is under 100 MB installed). The bundle identifier is `com.spacemendevsquad.openpresenter`.

## Decision

- **`packaging/`** holds one script per system and a shared list of the GStreamer plugins OpenPresenter uses (`gstreamer-plugins.txt`, with the systems each is for). `bundle_gstreamer.py` copies those plugins, GStreamer's plugin scanner, and every library they and the two programs link to (following `otool -L` on macOS, the PE import table on Windows) from the official GStreamer install. On Linux, `linuxdeploy` does the same and leaves out what every distribution has.
- **Layouts**, keeping what the programs already look for (the output engine beside the operator; the fonts beside it, in `../Resources/fonts`, or in `../share/openpresenter/fonts`):
  - macOS: `OpenPresenter.app/Contents/MacOS/` (both programs, universal: Apple Silicon and Intel, built for macOS 11), `Resources/` (fonts, icon made from `docs/assets/logo.svg`, license), `Frameworks/GStreamer/{lib,lib/gstreamer-1.0,libexec/gstreamer-1.0}`; the programs find GStreamer's libraries through an rpath to `Frameworks/GStreamer/lib`.
  - Windows: `bin\` (both programs, fonts, GStreamer's DLLs), `lib\gstreamer-1.0\`, `libexec\gstreamer-1.0\`, installed under Program Files with a Start menu entry and an uninstaller.
  - Linux AppImage: `usr/bin/`, `usr/share/openpresenter/fonts`, `usr/lib/gstreamer-1.0/`, `usr/libexec/gstreamer-1.0/`, plus the libraries linuxdeploy adds; a startup hook points GStreamer at the bundled plugins only.
- **Bundled plugins:** both programs start GStreamer through a small helper (`gstreamer_setup`, in the output engine and the `media` crate) that, the first time, adds the bundled plugin folder if the program is installed. Run from a build folder, nothing changes.
- **Windows:** release builds are GUI programs (`windows_subsystem = "windows"`), so no console window opens; debug builds keep theirs.
- **macOS signing**, when the secrets are set: every library and the scanner, then both programs (hardened runtime, with the camera and sound-input entitlements and the usage texts in `Info.plist`), then the app; the `.dmg` is signed, notarized with `notarytool` and stapled. Without secrets the build is unsigned, so forks and trial runs work.
- **`.github/workflows/release.yml`:** a pushed `v*` tag builds the three on GitHub's macOS, Windows and Linux runners (the Linux one on Ubuntu 22.04, the oldest supported, for glibc) and publishes them on a GitHub release with generated notes; a tag containing `-` is a pre-release. Running it by hand builds them without a release, keeping the files with the run. `packaging/README.md` explains releasing and the secrets.

## Alternatives considered

- **Bundling all of GStreamer:** simpler, but several hundred megabytes.
- **A `.pkg` installer on macOS:** a `.dmg` with the app is what people expect for a single app.
- **MSI (WiX) on Windows, Flatpak or `.deb` on Linux:** see the owner's choices in the Phase 12 plan.
- **Setting GStreamer's environment variables at startup on macOS and Windows:** changing the environment is `unsafe` in Rust 2024; adding the plugin folder through GStreamer's own registry is not.

## Consequences

- When code starts using a GStreamer element from a plugin not yet listed, the plugin must be added to `gstreamer-plugins.txt`, or the installed app won't have it; testing the installed apps catches this.
- The scripts can't be fully run on a developer's Mac that has only Homebrew's GStreamer; the workflow's hand-started run is the way to try them.
- The Windows installer and the AppImage are unsigned for now; the apps' own icons on Windows and Linux windows, and the macOS menu bar name outside the bundle, are separate Phase 12 work.
