# 0041 — Video brightness, "Video File Missing", and conversion speed

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0037 (playback), ADR-0039 (the message shown when a video can't play)

## Context

The owner asked:
1. Can video conversion use several threads to go faster?
2. A video whose file is missing should say **"Video File Missing"**.
3. A video that can't play should show a **gray box** in its shape on the black, so its place on the slide can be seen.
4. Is the steady 24 FPS shown while the Lightyear trailer plays the video's real frame rate?
5. A **brightness** setting for videos in the editor: **50% is as recorded**, lower is darker and higher is brighter (for dim projectors).

While checking item 4, a bug was found: video slides were drawn through the overlay shader, which puts a 60% dark box behind its picture (it is meant for the debug overlay). Every video slide was darker than it should have been.

## Decision

- **Conversion stays one at a time.** Measured on macOS (Apple Silicon, 1080p): the hardware encoder converts about 175 frames a second (600 frames in 3.4 s). Two conversions at once took 7.6 s, no faster than one after the other, and the encoder's thread and quality settings made no difference. The hardware encoder is the limit; more threads don't help.
- **The trailer really is 24 FPS** (23.976, as films are). A 60 FPS video (59.94) shows about 60 on the overlay.
- **Missing file:** when a video's file isn't in the video folder, the output shows **"Video File Missing"** with "Its file isn't in OpenPresenter's video folder. Add the video again." This message wins over the others (still converting, can't play).
- **Gray box:** the video's place is filled with a lighter gray (`#3A3A45`, was darker) behind every message, and the editor's placeholder uses the same gray. A video slide is always drawn in layers (below, video, above), so the box is the video's own shape, even when the database has no record of the video.
- **Brightness:** `VideoBox.brightness`, 0 to 100, **50 by default** (as recorded). The output multiplies the video's colors by `brightness / 50` on the GPU (0 is black, 100 is twice as bright, clipped at white). The editor's VIDEO section has a **Brightness** slider. It costs nothing extra per frame: it is one multiply in the shader that already draws the video.
- **Fix:** video slides are composed with a new `layer` GPU pipeline that only draws the picture (with brightness), not the overlay's dark box.
- **File format 12** and **protocol 15**: video elements have a brightness. Files without it read as 50.

## Alternatives considered

- **Running two or more conversions at once** — measured: no faster, and it doubles memory and disk use.
- **Software (x264) encoding on many threads** — GPL-compatible but large, and slower than the hardware encoder on the computers this app targets.
- **Brightness drawn into the video's pixels on the processor** — costs time on every frame; the shader is free.

## Consequences

- Format 12, protocol 15.
- Video slides look as bright as the video really is (they were darker before).
- A dim projector can be helped per video without editing the video.
