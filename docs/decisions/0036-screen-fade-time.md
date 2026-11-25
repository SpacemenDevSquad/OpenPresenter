# 0036 — A screen's own fade time

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8 (part 5)
- **Builds on:** ADR-0035

## Context

The owner asked for an **Override fade time** checkbox on screens. When it is ticked, a number field sets a fade time that displays using that screen use instead of the deck's. They also renamed the Config field for a screen's text boxes: it is **Content**, and its first option is **Standard text** (it was "Text" and "Its own text").

## Decision

- **Model:** `Design::fade_ms: Option<u32>` (screens only). `None` means the deck's fade.
- **Database schema 12:** `screens.fade_ms`.
- **Protocol 11:** the screen sent in `SetScreens` carries it. Files are unchanged, since screens aren't stored in them.
- **The output engine:** every display still starts the fade at the same moment, but each one's progress uses its own length: its screen's override, or the deck's. A display with a longer fade keeps animating after the others finish. With 0, the display cuts. The fade to black uses the override too.
- **The operator:** the SCREEN section has **Override fade time**. Ticking it starts the screen at the Settings → Deck default fade. A **Fade (s)** field, like the deck's (tenths of a second, 0 to 10), appears while it is ticked.

## Consequences

- Protocol 11, schema 12.
- Displays can finish a fade at different times. Each output window redraws only while its own fade is running.
