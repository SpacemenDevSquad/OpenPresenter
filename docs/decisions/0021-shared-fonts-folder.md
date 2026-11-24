# 0021 — One shared fonts folder

- **Status:** Accepted. Supersedes "compiled in" from ADR-0009; the bundled set is unchanged.
- **Date:** 2026-11-24
- **Phase:** 6

## Context

The bundled OFL fonts (9.4 MB) were compiled into `slide-render`. Both programs use it, so both carried a copy: about 19 MB of the roughly 60 MB installed app. The owner asked for one copy that both programs share.

## Decision

- The fonts stay in `crates/slide-render/fonts` (with their licenses and README) and ship as **one folder** next to the programs.
- **Finding the folder** (`slide_render::bundled_fonts_dir`). Both programs look, in order:
  1. `fonts` next to the program (Windows, portable copies);
  2. `../Resources/fonts` (inside a macOS app bundle);
  3. `../share/openpresenter/fonts` (a Linux install);
  4. the crate's own `fonts` folder (development: `cargo run`, tests).
- **Loading:** the font files are **memory-mapped**, not read into memory. The system keeps one copy in its file cache for both programs.
  - Measured on an M1 Pro (release build, 20 runs): `SlideRenderer::new` takes 0.43 ms, against 0.02 ms when the fonts were compiled in.
- **If the folder isn't found**, a warning is logged and the computer's own fonts are loaded, so slides still show text. Slides that name a bundled family then use the closest installed font.

## Alternatives considered

| Option | Why not |
|---|---|
| Keep both copies | About 10 MB for nothing. |
| One program draws and sends images to the other | A new channel between the processes; ADR-0005 keeps them independent. |
| Compile in only the default font as a safety net | Still two copies (about 1.6 MB), and the computer's fonts already cover a missing folder. |

## Consequences

- **Measured on Apple Silicon** (stripped): the programs went from 41.1 + 18.8 MB to 31.3 + 9.0 MB, plus the 9.6 MB folder: about **50 MB installed instead of 60 MB**.
- **Packaging (Phase 12)** must put the fonts folder at one of the places above.
- Copying only a program file elsewhere (without `fonts`) gives the computer's fonts.

## Update (2026-11-24, Phase 7)

The editor's font picker still built the fonts into the operator a second time, imported in `editor.slint` so each family shows in itself. Now the operator reads them from the shared folder too:
- They are read when the Edit tab first opens, on the background thread that already lists fonts.
- They are handed to Slint through its `unstable-fontique-012` font collection (`register_ui_fonts`). Startup doesn't change.
- The operator went from 31.2 MB to 21.5 MB.
- The app is about **40 MB** on Apple Silicon: 21.5 MB + 9.0 MB + the 9.6 MB folder.
- Like `unstable-winit-030`, the feature may change in a minor Slint release.

