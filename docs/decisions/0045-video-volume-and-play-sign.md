# 0045 — Video volume, and the play sign on posters

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0043 (the Playback window; replaces its Mute button), ADR-0044 (posters)

## Context

The owner asked:
- a **play sign in the middle of a video's poster**, so a video isn't taken for a picture;
- the Playback window's Mute button to become a **volume slider**: 50% is the video's own volume, 0% silent, 100% twice as loud;
- the bottom row in this order: **Play, Add Skip, Remove Skip, Loop, volume** (then Cancel and Done).

## Decision

- **The play sign** (the white triangle the gray box already had) is drawn on posters too, on a see-through dark circle so it shows on bright pictures.
- **`VideoBox.volume`**, 0 to 100, **50 by default** (file format 15, protocol 18). The sound is multiplied by `volume / 50` (`VideoBox::volume_factor`), with playbin's own volume.
  - Set in the Playback window's slider; heard in the preview while dragging; saved with Done.
  - The output plays at it, and a change to a live video is heard at once (only the sound changes; nothing jumps).
- Mute is gone: 0% is silent.

## Alternatives considered

- **A volume setting for the computer's sound output** — the owner asked for it per video, like Brightness, to even out loud and quiet videos.
- **Decibels** — the owner described it in percent around the natural volume.

## Consequences

- Format 15, protocol 18.
- Above 50% the sound is amplified and can clip on videos that are already loud.
