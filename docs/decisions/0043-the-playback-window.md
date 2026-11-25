# 0043 — The Playback window: Loop moves in, the preview plays only the trimmed part

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Changes:** ADR-0042 (the Trim window)

## Context

After trying the Trim window, the owner asked:
- call the button **Playback…** (more playback options will be added there);
- put the **start and end times** where Play and Mute were (under the timebar), without "Start" and "End" labels;
- move **Play and Mute** to the bottom left, with **Loop** to the right of Mute (Loop leaves the editor sidebar);
- the preview must **not play the trimmed-off parts**: it starts and stops wherever the bars are, as they are dragged.

## Decision

- The window is the **Playback window** (`playback.slint`, `controller/playback.rs`); the editor's VIDEO section has **Playback…** and Brightness.
- Under the timebar: the start time (left), where it is playing (middle), the end time (right). At the bottom: Play/Pause, Mute, **Loop**, then Cancel and Done.
- **Loop is saved with Done**, like the times. It is no longer in the sidebar.
- **The preview plays only between the bars.** Every Play (and every jump while playing) tells GStreamer where to stop (`VideoPreview::seek` takes a stop time), so it stops exactly at the end bar: it pauses there, or starts again at the start bar with Loop ticked. Play at the end bar starts at the start bar. Clicks on the timebar jump only between the bars. Moving the end bar while playing changes where it stops without a jump; moving the start bar jumps to it.

## Alternatives considered

- **Checking the position on a timer and stopping near the end** — up to a frame late, and the sound runs on. GStreamer's stop time is exact.

## Consequences

- No format or protocol change (Loop and the times were already saved on the video).
- Loop is changed only in the Playback window.
