# 0080 — Volumes for Audio Output and Audio Monitoring

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11

## Context

The owner asked for two volume sliders in Settings → Audio, one for Audio Output (what the audience hears) and one for Audio Monitoring (the Playback window's preview). Unlike the element sliders, where 50% is as recorded, **100% is the default and normal volume**: they can only make things quieter.

## Decision

- Each device choice in Settings → Audio has a **Volume** slider from 0% to 100%, 100% to start, applied when let go and kept in the operator's settings (`audio.output.level`, `audio.monitor.level`).
- **Audio Output:** the operator sends `Command::SetOutputLevel { percent }` after connecting and whenever it changes (**protocol 33**). The output engine multiplies every sound by it: videos, sounds on slides and live sound inputs, playing ones at once. Each keeps its own volume, so the two multiply.
- **Audio Monitoring:** the Playback window's preview plays at its video's volume times this, an open preview at once.

## Alternatives considered

- **A volume element in front of the sound device:** one place to set, but the default device has no sink of OpenPresenter's own to put it in front of.
- **Allowing up to 200%,** like the element sliders: the owner wants these only to make things quieter.

## Consequences

- At 0%, Audio Output is silent; sound still plays (and keeps time) as at any other volume.
