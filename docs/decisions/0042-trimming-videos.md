# 0042 — Trimming videos: start and end times, and a preview in the operator

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0037 (playback; changes its rule that only the output engine plays video), ADR-0040 (waiting copies)

## Context

The owner asked for a way to choose where a video starts and stops:
- a **Trim…** button in the editor's VIDEO section opens a **mini-player window**;
- the video plays there, with a **timebar** below it;
- **Start** and **End** fields show the times and can be typed in;
- a **bar at each end** of the timebar shows the start and the end, follows the fields, and can be dragged;
- if the video finishes converting while the window is open, its temporary copy must stay until the window closes (and the slide isn't live).

The owner chose: a **separate window**; the preview plays **with sound** (with a Mute button); changes apply with **Done** (Cancel or closing throw them away); times in **m:ss.ss** (hundredths).

## Decision

- **`VideoBox` gains `start_ms` (0 by default) and `end_ms` (`None`: to the end).** File format 13, protocol 16.
- **The output engine** plays only that part. A trimmed video starts paused; once GStreamer is ready it jumps to the start (to the exact picture) and is told where to stop, so it ends, or loops back to the start, there. A video with no trim starts as before. Changing the trim of a video that is on screen doesn't jump it: the change is used when it next loops or starts (no switch on screen, ADR-0040).
- **The operator plays the preview** (`media::VideoPreview`): `playbin` with its sound on the default output, pictures shrunk to at most 960 × 540 and shown in the window. This changes ADR-0037's "playback stays in the output engine": the operator now plays video, **only in the Trim window**. Slides are still only played by the output engine.
- **The Trim window** (`apps/operator/ui/trim.slint`, `controller/trim.rs`): the picture; the timebar (trimmed part in the logo gradient, a blue start bar, a violet end bar, a white line where it is playing; click or drag on it to jump); Play/Pause and the time; Mute; the **Start** and **End** fields (`83.4`, `1:23.45` or `1:02:03.45` are understood; something else puts the old time back); Cancel and Done.
  - The start stays at least 0.1 s before the end. Dragging a bar or typing a time also shows that picture.
  - An end at the video's end is saved as "to the end".
  - Trim… works with exactly one video selected. Done saves to that video if its slide is still being edited (as for a video placed after converting).
- **Waiting copies:** while the window is open, its video's copy isn't deleted (it is the file being previewed). It is deleted when the window closes, if the video was converted meanwhile and isn't live.

## Alternatives considered

- **Previewing through the output engine** (it sends pictures back) — a side channel for video pictures between the apps, and it would load the output during the show. Rejected.
- **A dialog inside the main window** — the owner chose a separate window.
- **Cutting the video file** — loses the rest of the video and would need converting again; the times cost nothing.

## Consequences

- Format 13, protocol 16.
- The operator plays sound while the Trim window plays.
- `docs/CLAUDE.md` Rule 3's GStreamer exception mentions the preview.
