# 0066 — Selecting blocks, and panning with the right button

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 3)

## Context

The owner asked for the Macros canvas to pan with the **right button** (a two-finger click on a trackpad), and for a **left-button drag** on the grid to select blocks with a box. The owner chose to have selected blocks:
- **move together**;
- be deleted with **⌘Delete**;
- be **copied, pasted and duplicated** (⌘C, ⌘V, ⌘D).

## Decision

- **Panning:** a right-button drag on empty canvas pans, within the pan limit (ADR-0065). Scrolling still pans, and pinch or ⌘-scroll still zooms.
- **The selection box:** a left-button drag on empty canvas draws a violet box. When the button is let go, every block it touches is selected; with ⌘ or Shift held, they are added to the selection. A click on empty canvas, or Esc, clears the selection. Selected blocks have a white outline.
- **Clicking blocks:** pressing a block selects it, unless it is already selected, so a selection can be dragged by any of its blocks. ⌘-click or Shift-click adds it to the selection or takes it out.
- **Moving together:** dragging a selected block takes, from each stack, its selected blocks and every block under them. They move as one. Only the stack that was grabbed snaps; the others keep their places beside it. Dropping them on the palette deletes them all.
- **Deleting:** ⌘Delete (Delete on Windows and Linux) deletes the selected blocks. The blocks under a deleted one close the gap, as in Scratch.
- **Copying:** ⌘C copies each stack's selected blocks, in order, as a column. ⌘V pastes them 24 units right of and below the originals, further each time, and selects the copies. ⌘D duplicates the selected blocks; ⌘X cuts them. The Edit menu does the same on the Macros tab.
- **No undo on this tab:** the Edit menu's Undo and Redo do nothing on the Macros tab, so they can't change the playlist out of sight.
- **Block widths:** the palette tells the controller how wide each kind of block is drawn, so the selection box and the pan limit use the real widths.

## Alternatives considered

- **Left-button drag pans, as before:** it left no gesture for selecting several blocks; the owner chose right-button panning.
- **Every dragged stack snaps:** stacks could snap onto each other in surprising ways; one snapping stack is predictable.

## Consequences

- There is no undo for blocks yet: a deleted block is gone (copy first if unsure).
