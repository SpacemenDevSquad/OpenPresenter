# 0074 — Hotkeys that run macros

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 11)

## Context

The owner wants keys that run macros, **even while another app is in front** (an operator may be in a browser or the sound software). The owner chose:
- **A Hotkeys page in Settings** that lists every macro with a key field.
- **Any key, with or without modifiers.** A key without ⌘, ⌃ or ⌥ gets a warning, since used everywhere it stops working in every other app.
- **The `global-hotkey` crate,** knowing that on Linux under Wayland hotkeys only work while OpenPresenter is in front.

Recording a hotkey needs the key that was physically pressed. Slint's key events only give the typed text, and on a Mac ⌥ changes it (⌥1 types "¡").

## Decision

- **New dependency: `global-hotkey` 0.10** (Tauri project; MIT or Apache-2.0; adds only itself to the build, as its other dependencies are already used). Operator only. It registers hotkeys with the system: Carbon hotkeys on macOS (no Accessibility permission), `RegisterHotKey` on Windows, X11 key grabs on Linux. It is started on the main thread before the controller, and its presses are handed to the UI thread with `invoke_from_event_loop`, with no polling.
- **Wayland:** where `WAYLAND_DISPLAY` is set (or the session says Wayland), no system hotkeys are made. The operator window's own key presses are matched against the hotkeys instead, so they work while OpenPresenter is in front.
- **Recording through Slint's winit hook** (a second use of ADR-0016's exception): `apps/operator/src/hotkeys.rs` reads the window's key events (physical key codes, which are the W3C codes `global-hotkey` uses, and the held modifiers) while a key field is recording. Slint keeps one hook per window, so the hook in `drops.rs` hands every event to the hotkeys first. While recording, the hotkeys are let go, so pressing one already in use reaches the window. Esc cancels; opening another tab stops recording. The operator still doesn't depend on winit itself.
- **Storage:** `model::Macro::hotkey` keeps `global-hotkey`'s text (`control+alt+Digit1`); database **schema 22** adds `macros.hotkey`. Giving a macro a hotkey another macro has takes it from that one. A duplicated macro has no hotkey.
- **Running:** a hotkey runs its macro as its pinned button does: lit if pinned, and not started again while a run from its button or hotkey is still going.
- **Shown** with the platform's symbols or names (⌃⌥1 on a Mac, Ctrl+Alt+1 elsewhere). A hotkey the system refuses (another app has it) says "Used by another app"; a bare key says "Blocks this key in other apps".

## Alternatives considered

- **Only while OpenPresenter is in front** (no dependency): the owner wants them to work from other apps.
- **Recording from Slint's key text:** no boundary change, but ⌥ combinations on macOS couldn't be recorded.
- **Setting a hotkey by right-clicking a macro:** the owner chose a Settings page listing them all.
- **Hotkeys in the output engine:** the operator owns macros (and runs them), and the output must stay simple.

## Consequences

- Hotkeys work only while the operator runs. Macros from a future remote go through the protocol as before.
- Hotkeys aren't shown on pinned buttons yet; that can come later if the owner wants it.
- On Linux under Wayland, hotkeys work only while OpenPresenter is in front.
