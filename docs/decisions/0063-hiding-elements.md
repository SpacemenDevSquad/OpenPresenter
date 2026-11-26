# 0063 — Hiding elements

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 10 (added by the owner)

## Context

The owner asked for an eye on every row of the slide's element list (ADR-0062). The eye is open by default, and a click opens or shuts it. A shut eye hides the element: it can't be moved, and it isn't drawn on any display or in the live preview.

## Decision

- **Model:** every element gets `hidden` (off by default) and `Element::hidden` / `set_hidden`. The setting is saved with the slide, so it lasts and can be undone.
- **Versions:** `.opp`/`.opd`/`.oplib` **format 21** and **protocol version 23**. Older files aren't converted before 1.0. The library database stores decks as JSON, with `hidden` defaulting to off, so it needs no schema change.
- **Drawn nowhere:** slide-render skips hidden elements. That covers the editor, thumbnails, the preview and every output.
- **Never played:** a hidden video or animated picture isn't one of the slide's moving layers, so the output engine doesn't play it. A hidden sound doesn't play either.
- **In the editor:**
  - a hidden element can't be clicked, selected (on the slide, in the list, by a dragged box or with ⌘A), moved or nudged, and it isn't a snapping target;
  - hiding an element takes it out of the selection;
  - its row stays in the list, dimmed, with a shut eye, so it can be shown again;
  - a click on the eye is one undo step.

## Alternatives considered

- **Hide only in the editor** (still shown on screen): this would help reach elements behind others, but the owner wants hidden elements kept off every display.
- **Keep the setting outside the slide** (in the editor only): it would be lost on reopening, and the output engine couldn't skip the element.

## Consequences

- A hidden element still travels with its slide (copy, duplicate, files) and keeps all its settings.
