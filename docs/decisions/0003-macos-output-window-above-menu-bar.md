# 0003 — macOS: output window above the menu bar instead of system fullscreen

- **Status:** Accepted
- **Date:** 2026-11-22
- **Phase:** 1

## Context

On macOS, winit's borderless fullscreen uses the system's own fullscreen mode: the window moves to a separate Space, and macOS decides what else appears on that display. While testing on a projector, the macOS menu bar and the window's title bar sometimes showed over the top of the slide. It happened with the mouse on the other display and no input at all. Earlier runs on the same machine were clean, so it depends on macOS state and user settings (such as "Automatically hide and show the menu bar in full screen"), not on anything the app controls.

That is not acceptable on a projector during a service. It will also get worse in Phase 3, when the operator app, not the output engine, is the frontmost app.

## Decision

On macOS only, the output window does not use system fullscreen. Instead:

1. It is created **borderless**, at the target display's position and size.
2. It is raised to **just above the menu bar's window level** (`NSMainMenuWindowLevel + 1`), so the menu bar and Dock can't cover it.
3. Its collection behavior keeps it **on that display in every Space** and out of Mission Control, window cycling and system fullscreen.
4. Its frame is set to the display's full frame, including the menu-bar strip.

This lives in `apps/output/src/macos.rs`. It uses `objc2-app-kit` 0.2, the version winit 0.30 already depends on, so no new crate is compiled. It needs one small `unsafe` block to turn winit's raw `NSView` pointer into a reference. The block is documented with a `// SAFETY:` comment.

Windows and Linux keep winit's borderless fullscreen, which there is a plain window covering the display (on Wayland, a fullscreen-on-output request).

Tested on macOS (M1 Pro) with a 1024×768 projector: no menu bar or title bar, including while another app is frontmost. Keys still reach the window. The first slide appears sooner (286 ms instead of ~350 ms), because there is no Space-switch animation.

## Alternatives considered

| Option | Why not |
|---|---|
| Keep system fullscreen | macOS may show the menu bar and title bar on the projector, depending on settings we don't control. |
| winit's `borderless_game` option | Hides the menu bar and Dock only while the output app is frontmost. It would break in Phase 3, when the operator is frontmost. |
| Screen-saver window level (1000) | Would also cover system alerts on that display, for no benefit over "just above the menu bar". |
| `objc2-app-kit` 0.3 | Would compile a second copy of AppKit bindings. 0.2 matches winit 0.30. Upgrade both together when winit 0.31 ships. |

## Consequences

- There is a small amount of macOS-specific code with one `unsafe` block, to re-check whenever winit is upgraded.
- On a single-display Mac, the output covers the whole screen, menu bar included. Quitting still works with `Esc` in Phase 1. From Phase 3 the operator controls the output's lifetime.
- Hotplug (Phase 2) must re-apply the frame when a display's position or size changes.
