# 0081 — Audio blocks in macros

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11

## Context

The owner wants macros to change volumes, in a new **Audio** category colored dark yellow: Audio Output's volume, Audio Monitoring's volume (ADR-0080), and the **current slide's** volume. The slide's is a temporary change: never saved, and gone as soon as another slide goes live.

## Decision

- **Three blocks**, each with a percent typed in (0 to 100, 100 to start; "%" may be typed):
  - **set audio output volume to X %** (`Block::SetOutputVolume`): does what Settings → Audio's slider does: saved, sent to the output engine, and the slider moves.
  - **set monitoring volume to X %** (`Block::SetMonitorVolume`): the same for Audio Monitoring.
  - **set this slide's volume to X %** (`Block::SetSlideVolume`): `Command::SetSlideLevel { percent }` (**protocol 34**). The output engine multiplies the live slide's sound (videos, sounds and live sound inputs) by it on top of Audio Output's volume, and goes back to 100% when another slide goes live. Nothing is saved.
- **Palette:** an Audio category (dark yellow, #8A6A0A) between Screens and Logic.
- Like the Settings sliders, the blocks only make sound quieter (at most 100%).
- Macros are kept as JSON, so the new blocks need no database change.

## Alternatives considered

- **"change volume by X %" blocks:** not asked for.
- **Letting the slide's volume go above 100%:** kept to 100% like the sliders; it can come later if wanted.

## Consequences

- A slide's volume set by a macro also ends when the same slide is shown again after another one.
