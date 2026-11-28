# 0093 — The app's version comes from the build

- **Status:** Accepted
- **Date:** 2026-11-27
- **Phase:** 12

## Context

The packaging scripts take the version to build (`build-app.sh 1.2.0-beta.1`) and name the installers after it, but the programs reported `Cargo.toml`'s version (1.0.0) in Settings, their logs, crash files and update checks. A `0.12.0-beta1` installer contained an app that said 1.0.0, so its update check would never see a 0.12.x release as newer. The owner doesn't want to edit `Cargo.toml` for each release.

## Decision

- Each program has one `VERSION` constant: the compile-time environment variable **`OPENPRESENTER_VERSION`** if it is set, otherwise `Cargo.toml`'s version (for a plain `cargo build`). Cargo rebuilds when the variable changes.
- The macOS, Windows and Linux packaging scripts set `OPENPRESENTER_VERSION` to the version they are given (the Docker script passes it on), so the installer's name, the macOS bundle version, the Windows installer's version and the app's own version always match.
- The scripts refuse a version that isn't `MAJOR.MINOR.PATCH` with an optional pre-release (`1.2.0`, `1.2.0-beta.1`), the form update checks compare. Pre-releases are written with dots (`beta.1`), so `beta.10` sorts after `beta.9`.
- The `logs` crate is given the version by each program rather than reading its own.

## Alternatives considered

- **Editing `Cargo.toml` for each release:** what the owner wants to avoid, and easy to forget.
- **A `build.rs` reading the version from git tags:** builds outside a git checkout (or before tagging) would get no version, and it adds a build script to both programs.

## Consequences

- `Cargo.toml`'s version only matters for developer builds; releases are numbered by the tag and the build command.
- A release built with different versions on different systems would report different versions: `packaging/README.md` says to use the same one everywhere.
