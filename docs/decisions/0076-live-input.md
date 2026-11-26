# 0076 — Live Input: a camera, a sound input or a display

- **Status:** Accepted (changes ADR-0073)
- **Date:** 2026-11-26
- **Phase:** 11 (step 10)

## Context

After trying the Live Video element (ADR-0073), the owner asked for it to become **Live Input**:
- It starts with **nothing selected**. The editor's **CONFIG** section chooses one of three input types: **Video**, **Audio** or **Display Capture**.
- **Video:** a VIDEO section with a **Source** (None to start) and **Brightness** (50% as it comes in, like a video).
- **Audio:** an AUDIO section with a Source and **Volume**. It shows as a small fixed-size **microphone icon**, like a sound element.
- **Display Capture:** the same as Video, but it captures one of the computer's displays.

The owner chose:
- **Video is picture only:** sound comes from a second Live Input set to Audio.
- **A Show Pointer checkbox** for display capture, off to start.
- **Every display is offered,** with the ones OpenPresenter outputs to marked "(Output)" (capturing one shows the picture inside itself).
- **A DISPLAY CAPTURE section** with Display and Brightness.

## Decision

- **Model:** `Element::LiveInput(LiveInputBox)` replaces `LiveVideo`. It has a `kind` (`LiveKind::None`, `Video`, `Audio`, `Display`), one `source` (`InputDevice`; a display is named by the label the output engine gives it, ADR-0004), `brightness`, `volume` and `show_pointer`, plus the background, outline, corners, class and hidden flag every element has. Changing the type clears the source. An Audio input is an **icon** (`Element::is_icon`, `shown_frame`): drawn only in the operator, at a fixed size, never resized or turned, and left out for Hide slide content's kinds; Video and Display count as videos.
- **Editor:** the Input menu is in CONFIG (in the screen's CONFIG on a screen). VIDEO, AUDIO or DISPLAY CAPTURE follow. Cameras and sound inputs are listed on a background thread; displays come from the output engine's display list, refreshed when it changes. The element list shows a camera, microphone or display symbol.
- **Placeholders** (`slide-render`): a gray box with a camera or display symbol and the source's name ("No Source", "No Display", or "No Input" before a type is chosen); an Audio input is a microphone icon on a dark circle, for the operator only.
- **Output:** cameras and displays are moving pieces, with their brightness. A display is captured with each system's source: `avfvideosrc` in screen mode on macOS (found by its place in AppKit's screen list, which the source counts by), `d3d11screencapturesrc` by its `HMONITOR` on Windows, and `ximagesrc` by its rectangle on Linux under X11. Wayland gives apps no display capture without asking each time, so nothing shows there. Audio inputs play through Audio Output while their slide is live, alongside slide sounds, and move with it when the device changes (ADR-0046).
- **Versions:** `.opp`/`.opd`/`.oplib` **format 23**, **protocol 30**.

## Alternatives considered

- **Keeping a sound option on Video:** the owner chose picture only, with Audio as its own input.
- **Leaving out displays OpenPresenter outputs to:** they are marked instead, so a second monitor that is also an output can still be captured.
- **Capturing a single window:** not asked for; displays only.

## Consequences

- macOS asks for the **Screen Recording** permission the first time a display is captured (and camera or microphone permission for those). The packaged app (Phase 12) needs the matching `Info.plist` entries.
- Live Video elements saved with format 22 don't open (no converters before 1.0).
