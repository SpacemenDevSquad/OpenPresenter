# 0079 — A small preview of a Live Input in the editor

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 10)

## Context

The owner wants to see, in the editor's sidebar, a small preview of a Live Input's camera or display, and for a sound input a sine wave that moves with the sound, to know the right input is chosen. Until now the operator only listed sources (ADR-0073, ADR-0076); the output engine opened them.

The owner chose to have **the operator open the source itself** while a Live Input is selected, rather than have the output engine send pictures over the protocol.

## Decision

- **`media::LivePreview`** opens a camera, display or sound input on a thread of its own and closes it when dropped. A picture comes about 15 times a second, 320 pixels wide in its own shape (a camera is asked for a small 16:9 mode, its pixels made square, as in ADR-0078). A sound input is measured (root mean square, from -50 dB, a quiet room's hiss, which shows as silence, to -10 dB, about 30 times a second) and never played.
- **The editor** runs one preview: for the one selected Live Input with a source, only while the Edit or Overlays tab is open. Selecting something else, choosing another source, or leaving the tab stops it. VIDEO and DISPLAY CAPTURE show the picture under the Source menu; AUDIO shows a line that is flat in silence and becomes a taller, tighter sine wave the louder the sound is (up at once, down gently), moving along and filling the box's width. A source that can't be opened says "Not available".
- **Display capture** needs to know where a display is: the output engine now adds `DisplayInfo::capture` (`CaptureSpot`: its AppKit screen index on macOS, `HMONITOR` on Windows, and its rectangle) to the display list, from the same lookup it captures with. **Protocol 32.** The capture sources are written in the `media` crate as in the output engine.
- **Boundaries:** CLAUDE.md Rule 3's exception for the `media` crate now also covers opening a Live Input's source for this preview.

## Alternatives considered

- **The output engine sends small frames:** works with capture cards only one app may open, but sends a steady stream of pictures between the apps.
- **A waveform of the real samples:** at this size it reads as noise; a sine as tall as the level shows "sound is coming in" at a glance.

## Consequences

- A camera is open in both apps while its Live Input is selected (macOS allows this). A capture card that only one app may open (some on Windows) may show "Not available" while the output engine has it.
- The operator asks for camera, microphone or Screen Recording permission too.
