---
paths:
  - "apps/operator/**"
---

# Operator UI (Slint)

- A `FocusScope` over something clickable needs `focus-on-click: false`. The default swallows any press made while it doesn't have focus.
- Slint counts two presses within 500 ms and 10 points as a double-click. Start a drag only after the mouse has moved 4 points.
- Keyboard shortcuts go in `src/commands/list.rs`, with a default per system. Never compare typed text in a key handler: ⌥ changes it on a Mac.
- Copy, paste and undo are handled by the tabs, not menu shortcuts, which would take them from text fields.
- Never replace winit's application delegate on macOS: it panics, whatever its documentation says. `src/window/macos.rs` adds a method to it instead.
- winit is reached only through Slint's hook, in `src/opening/drops.rs` and `src/hotkeys.rs`. It is not a dependency here.
- Slow work (files, database scans, devices) goes to a background thread; results come back with `invoke_from_event_loop`.
