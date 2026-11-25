# 0048 — A maximum resolution for imported videos

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9
- **Builds on:** ADR-0038 (converting to H.264, shrunk to 4K)

## Context

Older, slower computers struggle to play large videos. The owner asked for a **Settings → Video** checkbox, **"Set max imported video resolution"**; when ticked, a dropdown (4K, 1080p, 720p, 480p, …) sets the largest size. A larger imported video is converted down to it.

## Decision

- **`media::MaxResolution`**: 2160 (4K), 1440, 1080, 720 or 480 lines, as a 16:9 box **either way round**. For example 1080p keeps landscape videos within 1920 × 1080 and portrait ones within 1080 × 1920. Videos keep their shape and are never enlarged.
- `convert_video` takes the limit. Without it, the limit is 4K, as before. An H.264 video that fits is still only rewritten (fast, no quality lost); one that doesn't is converted with the computer's encoder at the smaller size.
- **Settings → Video**: the checkbox (off by default), and under it, when ticked, the dropdown (1080p when first ticked; the last choice is remembered while it is off). Both are greyed out while **Convert videos** is off, since only converting can shrink a video. Saved in `settings` (`video.max_resolution.on`, `video.max_resolution`).
- The limit applies to videos **converted from then on**, read when each conversion starts. Videos already stored keep their size.

Measured (macOS, Apple Silicon): the 1920 × 786 test trailer converted at the 720p limit to 1280 × 524 in 6.4 s.

## Alternatives considered

- **Re-converting stored videos when the limit changes** — slow, and a stored video may be in use; not asked for.
- **Limiting the height only** — portrait videos would stay huge; a box either way round treats both alike.

## Consequences

- A smaller limit means smaller files and lighter playback, with less detail on large screens.
