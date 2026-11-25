# 0044 — Skip sections, video posters and video names

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0042 and ADR-0043 (the Playback window), ADR-0023 (pictures in the database)

## Context

The owner asked for:
1. The **video's file name** in the editor sidebar, above Playback…, to see which video is there.
2. The editor's video placeholder to show a **thumbnail** of the video, stored like a picture in the database.
3. **Skip sections** in the Playback window: parts of the video left out while it plays.

The owner chose: an **Add Skip** button that adds a 5-second skip at the play line, several skips allowed, selected by a click and removed with Remove Skip or Delete; a selected skip's times can be **typed**; the thumbnail is the picture **1 second in**.

## Decision

- **Names (database schema 16):** `media.name` keeps the name of the file a video was added from; `StoredMedia.name`. The sidebar shows it ("2 videos" with several selected, "Video File Missing" if the video isn't recorded). Videos added before this show their stored file name.
- **Posters (schema 16):** `media::video_poster` reads the picture 1 s in (halfway through a shorter video), shrinks it to at most 640 × 360 and stores it as WebP **in the `images` table**, like any picture; `media.poster` names it. Pictures that are posters are never removed as unused.
  - Made on a background thread when a video is added, before it goes on the slide. Videos without one (added earlier) get one in the background after connecting, then the slides are redrawn.
  - `slide_render::ImageSource::poster` gives the renderer a video's poster: the placeholder draws it (on the video's background, under its outline) instead of the gray box. Without a poster, the gray box stays.
  - Posters are for the operator's editor, thumbnails and preview. The output plays the video itself.
- **Skips (file format 14, protocol 17):** `VideoBox.skips`, a list of `VideoSkip { start_ms, end_ms }`. `model::play_parts` turns the start, end and skips into the **parts that play**.
  - **The output** plays the parts as GStreamer *segments*: when one ends, the next is queued **without flushing**, so jumping over a skip and looping back to the start are seamless. A video with no trim or skips plays as before.
  - **The Playback window** draws skips in red on the timebar, each with a bar at both ends to drag (never over the next skip). **Add Skip** adds a 5-second skip at the play line (shorter if a skip or the end bar comes first; on a skip it selects that one). A click selects a skip: its two times replace the position under the timebar and can be typed. **Remove Skip** or Delete removes it. A click elsewhere on the timebar unselects it.
  - The preview plays only the parts, one at a time (a short jump at each skip in the preview; seamless on the output). Done saves the skips with the times and Loop.

## Alternatives considered

- **The poster in its own column (bytes) on `media`** — the owner asked for it to be stored as a picture; the `images` table already handles WebP, decoding and caching.
- **A poster at the video's start bar** — follows trims, but often a black first picture; the owner chose 1 second in.
- **Skipping with flushing jumps on the output** — a visible hitch at every skip; segments are seamless.

## Consequences

- Database schema 16, format 14, protocol 17.
- Adding a video takes a moment longer (its poster is made first, on the same background thread).
- Looping a trimmed or skipped video is now seamless on the output too.
