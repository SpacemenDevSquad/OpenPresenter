# CLAUDE.md — Development rules for OpenPresenter

These rules apply to **every** contributor, human or AI. Any AI assistant working in this repo (Claude or otherwise) must read and follow this file before changing anything. If a request conflicts with this file, say so before acting.

## What this project is

OpenPresenter is a fast, open-source (GPL-3.0) church presentation app written in Rust. It replaces ProPresenter. It runs natively on macOS 10.15+ (11+ on Apple Silicon), Windows 10+ and Linux. Read `README.md` for the overview, `features.md` for the feature list and `development_plan.md` for the phases.

---

## Rule 1: One step at a time

This is the most important rule.

- **Only work on the current phase** in `development_plan.md`. Check it before starting any task.
- **Do not build features from later phases**, even partially, even "while you're in there." No placeholder code for future features, no speculative abstractions, no unused parameters "for later."
- **Keep changes small.** One logical change per commit. If a task touches many unrelated things, split it.
- **Finish before moving on.** Code is done when it builds, passes tests, passes clippy, and is documented.
- If you think the plan is wrong or something from a later phase is needed now, **stop and ask** the project owner. Don't decide alone.

## Rule 2: Speed over everything

OpenPresenter must run well on ten-year-old hardware with integrated graphics. The budgets in `development_plan.md` are requirements.

- **Draw once, show many times.** Slide content is drawn into an image once, cached and uploaded as a GPU texture. Never re-lay-out or redraw text every frame.
- **Render on demand.** Only redraw when something changes or is animating. Idle should be near zero CPU/GPU.
- **Never block the output.** File I/O, importing, searching and decoding run off the render thread.
- **Startup does the minimum.** No network calls, no full library scans, no eager media loading at launch.
- **No allocations in the per-frame path** where avoidable.
- **Measure, don't guess.** If a change could affect performance, measure it (frame time, startup time) and note the numbers in the PR.
- Prefer simple, direct code over clever abstractions. Dynamic dispatch, heavy generics and extra layers all cost compile time and runtime.

## Rule 3: Architecture boundaries

```
crates/protocol      Command & Event types. The only API between processes.
crates/model         Pure data types. No I/O, no rendering, no UI.
crates/slide-render  Slide → RGBA image. No windowing, no GPU.
crates/ipc           The local socket both apps use to speak the protocol.
crates/presentation-file  .opp presentation files and .oplib library files.
crates/database      The local SQLite database: library, displays, settings.
crates/import-*      One crate per import format. Output = model types.
apps/output          Output engine: winit + wgpu windows, compositor, video.
apps/operator        Operator UI: Slint.
```

- **Two processes.** The operator UI and the output engine are separate processes that talk **only** through `crates/protocol`. The output must keep running if the operator crashes. Never add a side channel.
- **The shared database is storage, not a channel** (ADR-0008). Each table has exactly one app that writes it: the output engine writes `displays`; the operator writes the library and `settings`. One app never changes the other's tables to make it do something; that goes through the protocol.
- Every control action (next slide, clear, etc.) is a `Command`. Future network remotes reuse the same protocol, so design commands as if a remote device could send them.
- **Protocol changes are versioned.** Changing a `Command`/`Event` means bumping the protocol version and updating its docs.
- Dependencies flow downward: apps → feature crates → `model`/`protocol`. `model` depends on nothing internal.
- No crate other than `apps/operator` depends on Slint. No crate other than `apps/output` depends on winit/wgpu/GStreamer. *Exception (ADR-0016):* the operator reads dropped files through Slint's own winit hook (`unstable-winit-030`), in `apps/operator/src/drops.rs`, and reads key presses there for recording hotkeys (`apps/operator/src/hotkeys.rs`, ADR-0074); it never depends on winit directly. *Exception (ADR-0037):* the `media` crate (used by the operator) uses GStreamer to read, thumbnail and convert video and audio, on background threads only; playback stays in the output engine, except the Playback window's preview (ADR-0042); it also lists sound devices (ADR-0046), and cameras and sound inputs for Live Input, and opens the selected one for the editor's small preview (ADR-0073, ADR-0076, ADR-0079).

## Rule 4: Hard "no"s

- **No React, no Electron, no web views** in the app. The UI is native (Slint). An optional web *companion* (remote, stage display) may come later as a separate client of the protocol.
- **No cloud sync, accounts or telemetry.** The app makes no network calls unless the user turns on a network feature.
- **No `unsafe`** unless it is truly necessary, isolated in a small module, and has a `// SAFETY:` comment explaining why it is sound.
- **No GPL-incompatible dependencies.** `cargo deny check` must pass.

## Code standards

- **Formatting:** `cargo fmt`. CI rejects unformatted code.
- **Lints:** `cargo clippy --all-targets -- -D warnings` must pass. Don't silence a lint without a comment explaining why.
- **Errors:** library crates use `thiserror` with specific error types. Binaries may use `anyhow`. No `unwrap()`/`expect()` in non-test code unless the invariant is guaranteed and explained in the `expect` message.
- **Logging:** use `tracing`. No `println!` outside of CLI output. Never log in the per-frame path except behind a debug flag.
- **Naming:** clear, full words. `slide_index`, not `si`.
- **Platform code:** isolate it behind `#[cfg(target_os = "...")]` in small, clearly named modules. Every feature must work (or degrade cleanly) on all three platforms.
- **Comments explain *why*, not *what*.**

## Testing

- Every change that adds behavior adds tests.
- **Unit tests** live next to the code (`#[cfg(test)] mod tests`).
- **Snapshot tests** (`insta`) for `slide-render` output and for importers.
- **Importers** are tested against real sample files in `tests/fixtures/`. Never commit a song file unless it is public domain or the owner has confirmed it may be included.
- Bugs get a regression test before the fix.
- `cargo test --workspace` must pass on all three OSes in CI.
- **Manual testing** follows `development_plan.md` → *Releases and testing*. Phase pre-releases need hand testing on at least one platform. Public releases need every platform and the reference hardware. Always say which platform you tested on.

## Documentation

Docs are part of the change, not a follow-up.

- **Rustdoc** on every public item: what it does, and anything surprising. Each crate has a crate-level doc (`//!`) explaining its job and boundaries.
- **When you finish a feature**, update its status in `features.md`.
- **When you finish a phase**, tick its criteria in `development_plan.md`, move the *Current phase* marker, and add an entry to `CHANGELOG.md`.
- **Architecture decisions** (new dependency, file format, protocol design, platform workaround) get an ADR in `docs/decisions/NNNN-short-title.md` with: Context, Decision, Alternatives considered, Consequences. Record decisions, don't rewrite history: supersede old ADRs instead of editing them.
- **New ideas** go into `features.md` under **Future**, never into the current phase's code.
- Keep `README.md` accurate for a newcomer, especially build instructions.

## Dependencies

- Ask before adding a new dependency. Prefer well-maintained, widely used crates.
- Every new dependency needs: a reason, a GPL-compatible license, and acceptable compile-time and binary-size cost. Major ones get an ADR. Add it to (or remove it from) Settings → Credits (`apps/operator/src/credits.rs`, ADR-0083).
- Pin major versions in the workspace `Cargo.toml` (`[workspace.dependencies]`) and use them from there.

## Git workflow

- Branch from `main`: `phase-N/short-description` (e.g. `phase-1/crossfade`).
- **Conventional Commits:** `feat(slide-render): auto-fit text to bounds`, `fix(output): restore fullscreen after hotplug`, `docs: …`, `test: …`, `refactor: …`, `chore: …`.
- One logical change per commit. Commit messages say *why* when it isn't obvious.
- PRs describe what changed, how it was tested (which OSes), and any performance numbers.
- `main` must always build and pass CI.
- Tag a release at the end of each phase (`v0.N.0`).

## When to stop and ask

Stop and ask the project owner before:
- working on anything outside the current phase
- adding a dependency
- changing the protocol, a file format, or the architecture
- doing anything that could slow down startup or rendering
- deleting or rewriting a significant amount of existing code

When in doubt, ask. A short question is cheaper than undoing a wrong direction.

## AI assistant notes

- Read this file, then `development_plan.md`, before every session.
- State which phase and which "In scope" item a change belongs to.
- Don't claim something works without building and testing it. Say plainly what was and wasn't verified (e.g. "tested on Linux only").
- Keep explanations and docs in plain language. The owner should be able to understand every change.
