# 0072 — Undo on the Macros tab, and choosing what a screen hides

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 9)

## Context

The owner asked for two things:
- **Undo and redo on the Macros tab.**
- **More control over "Hide slide content" on screens:** with it ticked, a box of a fixed height lists kinds of elements, with Select All, to choose which of the live slide's elements displays using that screen leave out. Before, they left out the whole slide.

The owner chose:
- **Grouped kinds:** text boxes, shapes, images and videos.
- **Everything hidden to start,** as before.
- **An undo history for each macro,** kept while OpenPresenter runs.

## Decision

- **Undo:** each macro has its own `History` (the one the playlist and library decks use) of its blocks, started when it is first opened.
  - **Steps:** every saved change is one step: a drop, a typed or chosen value, a paste, a delete, a block pulled out.
  - **Keys:** ⌘Z steps back; ⌘⇧Z and ⌘Y forward. The Edit menu's Undo and Redo do the same on the Macros tab, and still never touch the playlist from there.
  - **Saving:** a step back is saved like any change.
- **Hidden kinds:**
  - **Model:** `Design::hidden_kinds` (`HiddenKinds`) holds text, shapes (rectangles, circles, triangles, stars, hearts), images and videos, all on by default. `screen_view` leaves out only those kinds of the live slide's elements. Sounds aren't drawn anyway.
  - **Database (schema 21):** `screens.hidden_kinds`, one bit per kind. Existing screens get all four (15), so they hide the slide as before.
  - **Protocol (version 28):** screens are sent to the output engine with this setting.
  - **In the Overlays tab:** with Hide slide content ticked on a screen, a 150 px box lists Select All, Text boxes, Shapes, Images and Videos as checkboxes. Select All ticks or unticks every kind, and is ticked when all are.
- **Palette notches:** each palette block's shape now sits at its corner. Left unplaced, Slint centered it at full size in its 80% space, shifting wide blocks further left; this was why the notches didn't line up.

## Consequences

- Database schema 21 and protocol version 28. No file format change: screens live in the library database only.
