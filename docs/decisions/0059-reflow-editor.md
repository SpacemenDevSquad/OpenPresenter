# 0059 — The Reflow editor

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 10 (step 2)

## Context

The owner wants to "quickly edit text across size, ignoring the size/style of the text, just focusing on content": fixing spelling mistakes and typos, and adding or changing words, without changing how any text box looks. ProPresenter's Reflow editor is a numbered list of each slide's text, with section labels and colors down the side, and an **Insert Slide Break** button. The sidebar's **Reflow** tab has been a placeholder since Phase 4.

The owner chose:
- **The whole grid:** every slide the Show grid shows (the playlist, or an opened library deck), with each deck's title above its slides.
- **Every text box** gets its own field.
- **Split and join:** Insert Slide Break (button or ⌘Enter) splits a slide at the cursor; Backspace at the very start of a slide joins it onto the slide before.
- **Edits apply as you type.**

## Decision

- **Rows** (`controller/reflow.rs`): for each deck, a heading row with its title, then one row per text box of each slide, in element order. A slide's first row shows its number and section label. The section's color runs down the side of its slides, until the next label. A slide with no text box gets a "No text" row. Dividers are left out. A screen's box that shows another slide's text (ADR-0035) is left out, because that text isn't its own.
- **Editing changes only the text:** `TextBox::set_text` keeps the box's font, size, color and place. Styled parts keep their style where their text didn't change.
- **As you type:** an edit applies **250 ms** after typing stops. The playlist or deck is then saved like any other edit, so the grid, the thumbnails and a live slide follow. Each pause is one undo step. While Reflow's own edits apply, the rows are not rebuilt, so the field being typed in keeps its cursor.
- **Insert Slide Break / ⌘Enter:** `Slide::split_at` cuts the text box at the cursor. One line break at the cut is dropped. The second half goes into a copy of the slide right after it: same elements and look, no label, not disabled. Its other text boxes keep their text on both slides, and the cursor moves to the start of the new slide.
- **Backspace at the start of any of a slide's fields:** `Slide::merge` adds each text box's text to the same box of the slide before, on a new line, and keeps the earlier slide's look. Extra boxes go into its last box. The box Backspace was pressed in always joins. Another box joins only if its text differs: a split copies the other boxes, so joining back gives the slide it was split from, with no doubled text (the owner's choice). Then the slide is deleted. This only works within one deck. The cursor goes to where the joined text starts in that box.
- **Undo:** ⌘Z, ⌘⇧Z and ⌘Y in a field go to the Show tab's undo and redo, not the field's own. Text not yet applied is applied first, so a split, a join, or the last typing is one step back. The rows are changed in place rather than replaced, so the field keeps the cursor and ⌘Z can be pressed again and again.
- Changes made in the Edit tab show in Reflow as soon as they are saved.
- Clicking into a field selects its slide in the grid (not live) and scrolls the grid there.
- The sidebar is wider (460 px instead of 280 px) while Reflow is open, so lines of lyrics fit.

## Alternatives considered

- **One big text area per deck**, with slide breaks typed as blank lines: closer to plain text, but slides with several text boxes, and styled parts, can't be mapped back reliably.
- **Only the selected deck:** less to scroll, but the owner wanted the whole grid.
- **Apply on leaving a field or on Enter:** fewer saves, but the grid and live slide would lag behind what's typed.

## Consequences

- No file format, protocol or database change.
- Rebuilding the rows after other edits is cheap (text only, no rendering). Slides are still drawn only when their content changes.
- A field shows plain text. Styling is changed in the Edit tab.
