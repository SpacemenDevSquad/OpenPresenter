# OpenPresenter

A fast, native, open-source (GPL-3.0) church presentation app in Rust, replacing ProPresenter. These rules are for every contributor, human or AI. If a request conflicts with them, say so before acting.

What is built and what is wanted is in `docs/features.md`. Why things are the way they are is in `docs/decisions/`; code comments cite those notes as `ADR-NNNN`.

## Commands

```sh
cargo build --workspace            # both programs: the operator starts the output engine beside it
cargo run -p operator              # after building the workspace
cargo test -p operator ui_tests    # one crate, filtered by name; prefer this while working
```

Before calling a change done (CI runs the same, with warnings as errors):

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny check                   # after changing dependencies
python3 .github/scripts/check-layout.py  # file length, and no tests in src/
```

## On its own

This repository stands alone. Its checks, tests and CI test only OpenPresenter: none builds or runs the web remote (OpenPresenter-Remote-Web) or checks the two together. Working together is tried by hand by the owner. Code and files only the web remote uses, such as its slide renderer, live in its repository.

## One step at a time

- Each branch is one feature or one bug fix. Nothing for other features, not even partly: no placeholders, unused parameters or abstractions "for later". New ideas go in `docs/features.md` as ⬜.
- One logical change per commit. Finish (built, tested, documented) before starting the next.

**Stop and ask the owner** before:

- starting a feature they haven't asked for
- adding a dependency
- changing the protocol, a file format, the database schema or the architecture
- anything that could slow startup or rendering
- deleting or rewriting a lot of existing code

## Architecture

| Where | Job |
|---|---|
| `apps/operator` | The window people use (Slint). Owns presentations and macros |
| `apps/output` | Draws to the displays (winit, wgpu, GStreamer). Owns what is live |
| `crates/protocol`, `ipc` | Messages between the two, and the socket that carries them |
| `crates/model` | Plain data. No I/O, drawing or UI; depends on nothing internal |
| `crates/slide-render` | Slide → image. No windows or GPU |
| `crates/database`, `presentation-file` | The SQLite library and settings; `.opp`, `.opd`, `.oplib`, `.opb` files |
| `crates/media` | Converting and previewing pictures, video, sound and live sources |
| `crates/import-*` | One crate per format |
| `crates/scripture` | Downloading Bible translations and the files they are kept in; listing YouVersion's |
| `crates/network` | The server on the local network: the remote's pages, and remotes' connections |
| `crates/logs`, `updates` | Log and crash files; signed updates |
| `crates/macros` | Macros without a window: the canvas's blocks, running them, and timers |
| `crates/https` | The one HTTPS client, for updates, Bible translations and the Web Remote |
| `crates/dialogs` | Messages, and the system's open and save dialogs |

- The two programs talk **only** through `crates/protocol`. The output must keep running if the operator crashes.
- The database is storage, not a channel. Each table has one writer: the output engine writes `displays`, the operator the rest.
- Every control action is a `Command`, safe to resend, as if a remote had sent it.
- Only `apps/operator` uses Slint. Only `apps/output` uses winit and wgpu. Only `apps/output` and `crates/media` use GStreamer.
- The two programs check on connecting that they are the same app version; messages need no version of their own. Changing a type saved in files is a new format version, because `postcard` stores no field names.
- From 1.0 on, whatever a released version saved must keep opening. Pre-release data is never converted.

## Layout (ADR-0021)

- No source, test or `.slint` file is longer than 400 lines, counting comments and blank lines.
- Files go in folders by what they do: sound in `audio/`, the Macros tab in `macros/`. Split by job, never into `part2.rs`.
- Code and tests are never in one file. Tests go in the crate's or app's `tests/unit/`, in the same folders as `src/`. The source file keeps only the hook: `#[cfg(test)] #[path = "…/tests/unit/….rs"] mod tests;`. Nothing is made public for a test.
- Every crate and app has a `README.md` that lists its files. Adding, moving, renaming or deleting a file, or changing its job, updates that README in the same commit.

## Speed

It must run well on a ten-year-old laptop. Breaking one of these budgets is a bug:

| What | Budget |
|---|---|
| Launch to a usable window | Under 1 s |
| Key press to the start of a transition | 1 frame |
| Transitions | Steady 60 fps on the reference hardware (`docs/user_testing.md`) |
| Idle CPU and GPU | Near zero |
| Memory, both programs, typical library | Under 300 MB |
| Installed size | Under 150 MB (macOS is at about 112) |

- Draw a slide once and show it many times. Never lay out or draw text per frame.
- Redraw only when something changes. Idle is near zero CPU and GPU.
- Files, imports, searches, decoding and device lists stay off the window and render threads.
- Startup does the minimum: no network, font scans, library scans or media loading.
- Measure anything that could affect speed, and report the numbers.

## Never

- Web views, React or Electron in the app.
- Cloud sync, accounts or telemetry. No network calls unless the user turns on a network feature.
- `unsafe`, unless unavoidable, in a small module, with a `// SAFETY:` comment.
- GPL-incompatible dependencies.
- Private or copyrighted files in the repository (songs, videos, keys). Use made-up or public-domain samples.

## Code

- Full, clear names: `slide_index`, not `si`. American spelling.
- Comments say *why*, not *what*. Every public item has rustdoc; every crate says its job and limits in `//!`.
- Libraries return `thiserror` types; programs may use `anyhow`. Outside tests, no `unwrap()`, and `expect()` only for a guaranteed invariant that it explains.
- Log with `tracing`, never per frame.
- Code for one system goes behind `#[cfg(target_os = …)]` in its own small module. Every feature works, or degrades cleanly, on macOS, Windows and Linux.
- Silence a lint only with a comment saying why.

## Tests

- New behavior gets tests. A bug gets a test that fails before the fix.
- Test behavior, not things that are fixed: no checks of constants, labels, fixed text or static positions.
- Tests are in `tests/`, apart from the code (see Layout). `slide-render` has PNG snapshots (`insta`): look at them before accepting new ones.
- Clicks and drags in the UI are tested without a window in `apps/operator/tests/unit/ui/`.
- Tests that need real files or devices run only when their `OPENPRESENTER_…` variable is set.
- Say exactly what was checked and on which system. Never claim something works without running it.

## Dependencies

After the owner agrees: check the license with `cargo deny check`, pin it in the workspace `Cargo.toml` with a comment saying what it is for, and add it to `apps/operator/src/credits.rs`.

## Docs

Part of the change, in plain words, and short.

- A finished feature: `docs/features.md`, and one line in `docs/CHANGELOG.md` under **Unreleased**.
- Something to try by hand: a row in `docs/user_testing.md`.
- A decision: edit its note in `docs/decisions/` so it is true today. Add a note only for a new topic.
- On-screen text is short: a few words, no explanations under controls.

## Git

- Branches come from `main`: `feature/short-description` or `bugfix/short-description`. `main` changes only by pull request.
- **AI assistants commit to the branch that is checked out, and nothing else:** never push, open pull requests, or create, switch or delete branches. The owner does.
- Conventional Commits: `fix(output): restore the window after hotplug`. Say why when it isn't obvious.
