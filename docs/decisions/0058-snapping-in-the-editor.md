# 0058 — Snapping in the slide editor

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 10 (step 1)

## Context

The owner asked for snapping while editing slides, "how any other element editing program would": moving elements should snap to the slide's sides, to the slide's center (across and down), and to other elements' centers. The owner chose, as in Keynote and PowerPoint:
- other elements' **edges** are targets too;
- **resizing** snaps the edge being dragged;
- **holding ⌘** (Ctrl on Windows and Linux) while dragging turns snapping off;
- **guide lines** show what an element snapped to.

## Decision

- **Targets** (`controller/editor/snapping.rs`, no UI, tested):
  - the slide's left, center and right (vertical lines) and top, center and bottom (horizontal lines);
  - every element not being moved: its edges and centers. A sound counts as its icon.
- **Moving:** the box around everything being moved snaps as one, each axis on its own. Its left, center or right goes to the closest vertical target, and its top, center or bottom to the closest horizontal one, when within **6 screen pixels** (turned into slide pixels from the editor's zoom).
  - The editor already sends the position the mouse alone gives, measured from where the drag started, so snapping is applied fresh at every step: nothing builds up, and moving on unsnaps.
- **Resizing:** only the edges the handle moves snap (a corner handle snaps both of its edges), never past the opposite edge. The Size lock and Shift still keep the shape after snapping.
- **⌘** held during a drag (read from each pointer move) skips snapping. ⌘ held when pressing still adds to the selection, as before, so ⌘ is pressed once the drag has started.
- **Guides:** each target line the snapped edges or centers sit on is drawn as a 1-pixel line in the logo's violet, over the elements. Slide lines run across the slide; element lines run over both elements. They clear when the drag ends.
- The same in the Edit tab and the Overlays tab, which share the editor.

## Alternatives considered

- **Equal-spacing guides** (PowerPoint, Figma) — the owner chose edges and centers only, for now.
- **A setting to turn snapping off** — ⌘ per drag was chosen.

## Consequences

- No file format or protocol change.

## Later change (same step): arrow keys

The owner asked for the arrow keys to fine-tune: with elements selected (and no text being typed), each press moves them **2 slide pixels** in that direction, without snapping. Each press is saved, so it can be undone. With nothing selected, the arrows do what they did before.
