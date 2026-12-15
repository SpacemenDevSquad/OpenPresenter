# 0018 — Typing on the styled text, and styling selected characters

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 6

## Context

ADR-0017 gave text boxes styled parts, so ProPresenter title slides (a big title with a smaller author line) import exactly. But the editor could only style a whole box. The owner can't make the parts the same size, or make one word bold or one line smaller, without ProPresenter. They asked to do all of this in OpenPresenter.

- **Slint's text field can't do it.** It edits plain text in one style; its styled-text element only displays.
- **The owner chose WYSIWYG:** type on the text as it really looks, with the toolbar applying to the selected characters, or to the whole box when nothing is selected.
- **Settings that apply to a selection:** font, size, weight, italic, underline, strikethrough and color.

## Decision

### Typing

- While a box is being typed into, the editor's slide image shows it **as it will look**, styled parts included. Before, a plain text field covered the box.
- **The caret and selection** are drawn on top of the image, from where the renderer laid the text out:
  - `SlideRenderer::text_geometry` gives every caret position, line by line, in slide pixels.
  - It uses the same layout as drawing: Autosize, wrapping, justify, vertical alignment.
  - Positions are mapped back to the typed text even when ALL CAPS changes byte lengths.
  - The drawing thread measures it with each editor image.
- **An invisible text field takes the keys.** It sits at the caret and is see-through, with no caret of its own. So every keyboard, input method, copy and paste, word-by-word movement and the field's own undo keep working. It reports its text, caret and selection; the box's styled parts follow the text (`TextBox::set_text`).
- **The editor moves the caret itself where the field's own lines would be wrong:**
  - Up/Down, Home/End and ⌘←/⌘→ follow the drawn lines;
  - a click places the caret, a drag or Shift-click selects, a double-click selects a word.
  - It then tells the field (`set-selection-offsets`).

### Styling

- With characters selected, the toolbar **shows the selection's style** (at its start) and **changes only the selection** (`TextBox::style_range`). This covers font, size, weight, italic, underline, strikethrough and color.
- **⌘B, ⌘I and ⌘U** toggle bold, italic and underline.
- With nothing selected, the toolbar styles the whole box, as before (ADR-0017).
- **Box-wide only:** Autosize, ALL CAPS, alignment, vertical alignment, background and outline.
- **Tidying:** styled parts that end up like the box are removed, and neighbors that look the same are joined. Making the parts of a title slide the same size leaves a plain box.

No format change: this edits the styled parts from ADR-0017.

## Alternatives considered

| Option | Why not |
|---|---|
| Select in the typing field, styled once typing stops | Simpler, but not WYSIWYG while typing. The owner chose WYSIWYG. |
| Our own key handling with no text field | Would lose input methods (Chinese, Japanese, Korean), the system clipboard and much tested editing behavior. |
| Show the styled text in Slint's own text element over the box | Slint lays text out differently, so the caret would drift from what's drawn on the projector. |

## Consequences

- Each keystroke redraws the editor image on the drawing thread (as typing did before, for the slide behind the field). The caret uses the last measured layout until the new one arrives. Not yet measured on old hardware.
- **Known gaps:**
  - While an input method is composing (before a character is committed), the composition isn't drawn.
  - At a wrapped line's end, the caret shows at the end of the upper line.
  - Paragraph alignment and line spacing stay per box.

## Update (2026-11-24, after the owner's testing)

- **The size field** applies on Enter or when it's left, not on every keystroke, and has up/down arrows (like a spin box's) that don't take the keys. The invisible typing field reports its caret only while it has the keys, and gets the editor's caret and selection back when it gets them again. Before, clicking into the size field cleared the selection.
- **A size for a whole box** now makes all of it that size, as the other settings do. This replaces ADR-0017's "a new font size scales the parts with it".
- **"Multiple":** where a box (or the selected text) mixes fonts, sizes, weights, I/U/S or colors, the toolbar says so. The same goes for the background and outline colors of several elements.
- **Clicks:** a double-click selects a word and a triple-click a line (the text between line breaks), as in other apps.
  - Only clicks that weren't drags, within half a second and a few screen pixels, count.
  - A drag starts only after the mouse moves 3 pixels, so a click's wobble doesn't shrink what it selected.
  - Dragging after a double- or triple-click extends by whole words or lines.


## Update (2026-12-15, after the owner's release testing)

- **Every second press was lost.** The `FocusScope` around the invisible typing field covers the text, and Slint's default (`focus-on-click`) made it take any press made while the typing field had the keys. Double-clicks and drags needed many tries. It is off there now.
- **A double-click starts typing with the word selected**, and a third click selects the line (the owner's choice). Presses made before the text has been drawn wait for it instead of being dropped.
- **Clicks count as one double- or triple-click within 10 points**, as in Slint. It was 6 pixels, which is 3 points on a Retina screen.
- **Words are found from the letter under the mouse**, not the nearest gap between letters: the last half of a letter is still its word, and a space or a sign selects itself rather than nothing or the next word.
