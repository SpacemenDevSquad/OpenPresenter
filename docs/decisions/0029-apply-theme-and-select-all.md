# 0029 — Applying a theme to slides, and Select All

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8
- **Builds on:** ADR-0026, ADR-0027

## Context

The owner asked for:
- **Apply Theme** in the Show tab's slide right-click menu, for one or several selected slides. It gives them a theme's look, with a **warning that everything on the slides except the text will be removed**.
- **⌘A (Ctrl+A):** select every element on a slide in the editor, or every slide of the playlist or open deck in the Show tab.

## Decision

- **Apply Theme…** is in the slide menu, in the Show grid and in the Edit tab's slide list.
  - It acts on the selected slides when the right-clicked one is among them, otherwise on that slide.
  - It opens the **theme dialog** (ADR-0027) with the themes that have an import box (there is no "No theme" here). A **preview** shows the first slide as it will look. A **red warning** says everything except the text will be removed. **Apply** confirms.
  - Each slide becomes the theme with the slide's text in the import box (`Design::applied_to`). Its label and whether it is disabled are kept, and its other elements are removed.
  - If the theme's aspect ratio differs from the deck's, the theme is **scaled to the deck's size**, so the deck keeps its shape.
  - The change is saved like any slide change, so **⌘Z undoes it**. Pictures that only the removed elements used are cleaned up once nothing (undo included) uses them.
  - With no theme that has an import box, a message explains how to make one.
  - The import dialog and this one share code (`controller/themes.rs`), and both remember the last theme chosen.
- **⌘A** is handled by each tab's keys, not a menu shortcut, because a menu shortcut would take ⌘A from text fields.
  - In the Show tab it selects every slide shown: the playlist's, or the open library deck's.
  - In the Edit and Overlays tabs it selects every element on the slide.
  - While typing in a text box, ⌘A selects the box's text, as before.

## Alternatives considered

- **Keep the slide's other elements under the theme:** the owner asked for only the text to be kept.
- **Change the deck to the theme's aspect ratio:** it would reshape the slides the theme wasn't applied to.

## Consequences

- Applying a theme can't lose more than ⌘Z can bring back.
