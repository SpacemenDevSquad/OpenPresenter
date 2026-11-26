# 0054 — Animated GIFs play on the output

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 5)
- **Builds on:** ADR-0023 (animated GIFs are stored whole), ADR-0053 (any number of moving elements per slide)

## Context

Since Phase 8, an animated GIF is stored as it is (rewritten without metadata; single-frame GIFs become WebP) and shown still. The owner asked for GIFs to play, treated like pictures otherwise (no conversion), with no limit on how many move on one slide.

## Decision

- **Which pictures move:** a picture stored as a GIF (`ImageKind::Gif`). Only animated GIFs are kept as GIFs. The output's drawing thread asks the database for a picture's kind and size (`Database::image_info`, without reading its bytes) and treats GIFs as moving elements, like videos (ADR-0053).
- **`GifPlayer`** (`apps/output/src/gif.rs`):
  - A small thread reads the GIF from the database and decodes its frames with the `image` crate, already in the output through `slide-render`, so nothing new is added. Frames are premultiplied: GIF pixels are opaque or fully see-through.
  - Each frame shows for its own time. Frames asking for less than 20 ms (often 0) show for 100 ms, as browsers do.
  - It loops, keeping only the newest frame for the window thread, which wakes as for videos (one wake-up for all moving pieces).
  - After the first loop the frames are kept if they fit in 64 MB, so a looping GIF is decoded once. A larger one is decoded again on each loop instead of filling memory.
- **Copies of one GIF share a player and a texture:** they always show the same frame. Each video still gets its own player, since copies may be trimmed differently.
- The editor, thumbnails and preview show a GIF's first frame, as before.

## Measured

macOS, M1 Pro, release build, output on the built-in display at 4112 × 2658, with a 1.6 MB animated GIF:

| Slide | Output CPU (share of one core) | Memory |
|---|---:|---:|
| 25 copies of the GIF, before sharing players | about 140% | 2.15 GB |
| 25 copies of the GIF, sharing one player | about 25% | 276 MB |
| 12 videos and 13 copies of the GIF | about 93% | 680 MB |

Frames drew in 0.2 ms; the display kept above 100 frames per second.

## Alternatives considered

- **Playing GIFs through GStreamer** like videos — needs a GIF decoder plugin that isn't always installed; the `image` crate is already there.
- **Converting GIFs to video** when added — the owner asked for GIFs to stay pictures.
- **A player per copy** — measured: memory grew with every copy.

## Consequences

- A slide full of different large GIFs keeps each one's frames in memory, up to 64 MB each.
