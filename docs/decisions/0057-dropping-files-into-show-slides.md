# 0057 — Dropping pictures, videos and sounds into a slide of the Show grid

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9
- **Builds on:** ADR-0016 (dropped files), ADR-0023 (pictures), ADR-0037 (videos), ADR-0055 (sounds)

## Context

The owner asked to drag a picture, video or sound file from Finder onto a slide in the **Show** tab and have it go into that slide:
- pictures and videos fill the slide as far as they can **without changing shape**;
- a sound's icon goes to the slide's **top-right corner**.

The owner chose: pictures and videos go **on top** of what is on the slide; several files dropped at once **all go into that slide**; the slide under the mouse is found on **macOS and Windows**, while on Linux the drop goes to the **selected** slide.

The window library (winit 0.30) reports dropped files but **not where** they were dropped, and Slint sees no mouse movement during a drag from another app.

## Decision

- **Where the mouse is:** when the first file of a drop arrives, `drops.rs` asks the system for the mouse position and turns it into a position in the window. This stays in the one module that already uses winit through Slint's hook (ADR-0016), in small platform blocks:
  - **macOS:** AppKit's `NSEvent::mouseLocation` (one more feature of the `objc2-app-kit` already used, and `NSArray`/`NSGeometry` of `objc2-foundation`), with the main screen's height to turn it top-down;
  - **Windows:** `GetCursorPos` from **`windows-sys`** (MIT/Apache, version 0.61, already in the build through other libraries; now a direct dependency of the operator on Windows only);
  - **elsewhere:** unknown (Wayland doesn't tell apps).
- **Which slide:** the controller passes Slint a pointer move to that position. The slide card under it reports it at once (a `pointed` callback from its touch area's move event), giving the slide's number in the grid. Without a position, the first selected slide is used. Outside any slide, the drop is handled as before.
- **What happens:** the pictures, videos and sounds among the dropped files go into that slide of what the grid shows (the playlist, or an opened library deck). Other files are handled as before.
  - Pictures are converted and videos and sounds copied in the background, as when added in the editor (videos and sounds then convert as usual).
  - Each is then put **on top** of the slide, if the grid still shows the same playlist or deck, and saved like any change to it (undo works).
  - Pictures and videos get the **largest frame of their shape that fits** the slide, centered. Sounds go 40 slide pixels in from the top-right corner.
  - Added videos and sounds now carry where they go (`MediaTarget`: the editor's slide, or a Show grid slide).

## Alternatives considered

- **Always the selected slide** — works everywhere, but the owner wants to drop straight onto a slide.
- **Reading the mouse through winit** — winit 0.30 has no position during or after a file drag.
- **A crate for the mouse position on every system** — a new dependency for two system calls.

## Consequences

- On Linux, files dropped on the Show tab go to the selected slide.
- `windows-sys` is a direct dependency on Windows.

## Later change (same phase): highlighting the target while hovering

The owner asked for the slide under the mouse to be highlighted while files are dragged over it. winit only reports that files started hovering (`HoveredFile`) and stopped (`HoveredFileCancelled`), with no movement. So while files hover, `drops.rs` reads the mouse position from the system every 50 ms and, when it moved, passes it to Slint as a pointer move. The slide card under it reports itself, and it shows a blue border and a light tint.
- Polling stops on drop, when the drag leaves, or once the mouse is outside the window (in case the system doesn't say), so it costs nothing otherwise.
- No highlight on Linux, where the position is unknown.
