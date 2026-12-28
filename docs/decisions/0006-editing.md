# 0006 — Editing slides and playlists

- **Status:** Accepted

## Decision

**One editor.** The Edit and Overlays tabs use the same one, for library decks, playlist slides, props, themes and screens. Changes are drawn in the background and sent to the output when an edit finishes, not on every mouse move.

**The right bar** has two tabs: **Slides**, for the deck and the edited slide (deck options, the slide's label, transitions, song details), and **Elements**, for the slide's elements and what is selected. The Overlays tab shows only Elements.

**Typing on the slide.** While typing, the slide shows the text as it will really look. The caret and selection are drawn over it, from where the renderer laid the text out (`SlideRenderer::text_geometry`). An **invisible text field** takes the keys, so input methods, copy and paste, and the system's own editing keep working.

- With characters selected, the toolbar styles only them; otherwise the whole box. Where styles differ it says "Multiple".
- With only a caret, italic, underline, strikethrough, raised and lowered change nothing yet: they apply to what is typed next there, as in word processors. Moving the caret drops them. Font, weight, size and color still change the whole box.
- A double-click starts typing with that word selected; a third click selects the line. A word is found from the letter under the mouse, and presses made before the text is drawn wait for it.

**Moving and resizing.**

- A drag starts after 4 points, so a shaky double-click moves nothing.
- Elements snap to the slide's edges and center, and to each other's, within 6 screen pixels. Holding ⌘/Ctrl turns it off. Each step is worked out from where the drag started, so nothing drifts.
- A turned element resizes along its own sides, and snaps by the upright box around it.
- Dragged elements are drawn once on their own, and the window moves those pictures. A line being bent changes with every step, so the window draws its shape itself (`line_commands`).

**Lines** are pressed only where they are, not in the whole box around them.

- The first click selects. A click on the selected line adds a point there; dragging the point curves the line.
- A press selects a point, ⌘/Ctrl-click several. Dragging, the arrow keys and deleting then act on the points instead of the line. Any point can be deleted, the ends too; when fewer than two would be left, the whole line goes. A double-click deletes nothing, so no point is lost by accident.
- Points snap like elements, and to the line's other points. Shift turns an end dragged alone in 15° steps.

**Cropping** pictures, videos and live pictures is in percent, so it survives a change of resolution. The box shrinks with the crop and the picture stays where it was.

**Undo** keeps whole copies of the playlist or deck (200 steps, kilobytes each), one history for each thing edited. A drag or a burst of typing is one step.

**The clipboard** is the app's own. Copy, paste and undo keys are handled by the tabs, not the menus, because a menu shortcut would take them from text fields.

**Deleting** takes ⌘Delete (Delete on Windows and Linux), so a stray Backspace deletes nothing.

**Reflow** (a sidebar tab) lists the text of every slide shown, one field per text box. Typing changes the words, never the look. ⌘Enter splits a slide; Delete Slide Break, or Backspace at the start, joins it to the one before. Its ⌘Z is the playlist's undo.

**Dropping files on the window** does what the menu item for that kind of file does. Pictures, videos and sounds dropped on a slide of the Show grid go into it. Slint has no event for dropped files and winit doesn't say where they landed, so `drops.rs` listens through Slint's `unstable-winit-030` hook and asks the system where the mouse is. The operator still never depends on winit itself.

## Why not

- **Slint's own text field over the slide:** one style only, and laid out differently from the projector.
- **Handling every key ourselves:** would lose Chinese, Japanese and Korean input.
- **Recording each change as a reversible command:** many kinds of change, each easy to get wrong.
- **Cropping in source pixels:** means something else when the source's resolution changes.

## Watch out

- A `FocusScope` over the text must have `focus-on-click: false`. The default took every second press, which made selecting text unreliable. `apps/operator/tests/unit/ui/` clicks through the real UI to catch this.
- Text being composed by an input method isn't drawn until it is committed.
- On Linux, dropped media goes to the selected slide, since the position isn't known. Dropping doesn't work at all on Wayland.
- `unstable-winit-030` may change in a minor Slint release.
