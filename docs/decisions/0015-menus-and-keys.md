# 0015 — The menu bar, command keys and hotkeys

- **Status:** Accepted

## Decision

**Command keys.** Every shortcut is in one list, `apps/operator/src/commands/list.rs`, with a default for macOS and one for Windows and Linux. The user can change each on **Settings → Hotkeys**; one key per command. Typing and dialog keys (arrows, Esc, Return) stay fixed. A new shortcut goes in that list, never into a key handler.

**Macro hotkeys** work while another app is in front, through `global-hotkey`. Any key may be used; a bare one warns that it is blocked in other apps. Choosing a key another macro has takes it from that one.

**Keys are matched by the physical key**, read through the same winit hook as dropped files (0006). Slint gives only the typed text, and on a Mac ⌥ changes it (⌥1 types "¡").

**The macOS Window menu.** Slint doesn't tell macOS which menu is the Window menu, so `macos.rs` registers it, and macOS adds Fill, Center, Tile and moving to another display. It also turns off automatic window tabs and the extra full-screen item. It registers again whenever Slint rebuilds the menu bar.

## Why not

- **Slint's `KeyBinding`:** matches typed text, so ⌥ combinations would fail.
- **Hotkeys in the output engine:** the operator owns macros.

## Watch out

- Wayland has no system-wide hotkeys: they work there only while OpenPresenter is in front.
- Copy, paste and undo must not become menu shortcuts that text fields never see (0006).
- Several commands may share a key when they apply in different places.
