# 0065 — Saving macros, and moving around the Macros canvas

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 2)

## Context

After the Macros tab was set up (ADR-0064), the owner asked for:
- **Managing macros:** a **+** at the top of the macro list to add a macro. Right-click a macro to **rename**, **duplicate** or **delete** it, or click it and press **Enter** to rename it.
- **Saving:** each macro keeps its blocks, even though they don't run yet.
- **Pan limit:** the view can't be scrolled out "into the middle of nowhere". It goes only as far as the blocks, so they can't get lost.
- **Zoom buttons:** zoom in, zoom out and return to center, in the canvas's bottom-right corner, drawn as symbols, clear of the sidebar.
- **Colors:** Events in the app's violet, Output dark green, Slides dark blue, Control dark red.

The owner chose:
- macros are kept in the **library database**, but not in `.oplib` exports yet;
- the blocks **never leave the view**, and an empty macro can't be panned;
- **center** puts the blocks in the middle of the view at the same zoom;
- deleting a macro **asks first**.

## Decision

- **Model:** `Macro` has a name and its stacks. A `BlockStack` has a top-left corner (whole canvas units) and its blocks, top to bottom. `Block` lists the sample blocks.
- **Database (schema 17):**
  - A `macros` table holds each macro's id, place in the list, name, and stacks (JSON, like slides). Only the operator writes it (ADR-0008).
  - `macros`, `add_macro`, `save_macro` and `delete_macro` read and change it.
  - New macros and duplicates go at the end of the list.
- **Operator:**
  - **Loading:** the list is read the first time the tab opens, not at startup, and the first macro opens.
  - **Adding:** + adds "Untitled Macro", or "Untitled Macro [1]" and so on if that name is taken.
  - **Duplicating:** a duplicate is named like a duplicated deck ("Name [1]").
  - **Renaming:** in place. Enter saves, Esc cancels, an empty name keeps the old one.
  - **Deleting:** asks first ("This can't be undone"), then opens the next macro.
  - **Saving:** a macro's blocks are saved whenever a drag ends.
  - **With no macro:** blocks can't be added, and the canvas says "Click + to add a macro."
- **Pan limit:** the controller sends the area the blocks cover. For this it counts every block as 200 canvas units wide, because the window sizes blocks to their words. The window then keeps that area within 80 px of the canvas between the sidebars, after every pan, zoom, and change to the blocks. An empty macro doesn't pan. Opening a macro centers the view on its blocks.
- **Zoom buttons:** round buttons in the bottom right of the canvas, left of the palette. They show a magnifier with +, a magnifier with −, and a target ("Center": the blocks in the middle, at the same zoom).
- **Colors:** Events #8B5CF6 (the app's violet), Slides #1F4E9E, Output #1E7B45, Control #A8322D. The outlines are a lighter shade, so dark blocks still stand out on the dark grid.

## Alternatives considered

- **Macros inside each playlist:** the owner chose the library, so every playlist can use them.
- **Half a screen of margin past the blocks:** blocks could still end up almost out of view.
- **Measuring each block's width exactly:** that would mean sending the window's text sizes back to the controller. A fixed width is close enough to keep blocks in view.

## Consequences

- Database schema 17. Older databases are upgraded in place.
- No file format or protocol change: macros aren't exported or sent to the output engine yet.
