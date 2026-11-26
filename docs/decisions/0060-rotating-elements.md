# 0060 — Rotating elements

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 10 (added by the owner)

## Context

The owner asked to be able to rotate slide elements. The owner chose, as in Keynote and PowerPoint:
- a **handle** to drag above the selected element, with Shift for 15° steps;
- an **Angle** field in the inspector, to type an exact value;
- **every element but sounds** can be turned. A sound is only an icon the operator sees, so there's nothing to turn for the audience.

## Decision

- **Model:** `Frame` gets `rotation`: how far the element is turned clockwise about its center, in whole degrees from 0 to 359. `x`, `y`, `width` and `height` stay the box before turning, so sizes, fonts and text layout don't change when an element turns. `Frame::bounds` gives the upright box around a turned element.
- **Versions:** `.opp`/`.opd`/`.oplib` **format 19** and **protocol version 21**, as with every model change. Older files aren't converted before 1.0. The library database stores decks as JSON with `rotation` defaulting to 0, so it needs no schema change.
- **Drawing (slide-render):** a turned element is drawn upright into an image of its own, which is then turned about the element's center onto the slide. The same code works for every kind of element. It costs one extra image per turned element, and only when the slide is drawn (drawn once, shown many times). A turned text box's text is kept inside its box.
- **Videos and animated pictures (output engine):** the layer shader turns its rectangle about its center. The angle and the window's shape go in the layer's existing settings, so nothing extra happens per frame. Their background and outline are drawn turned in the still images.
- **Editor:**
  - **Display:** the element's outline, handles, and the caret and selection while typing are turned with it (Slint's `transform-rotation`). Slint turns the mouse with them, so clicks and typing land in the right place.
  - **Moving:** dragging a turned element turns the mouse's movement back onto the slide, so the element follows the mouse.
  - **Resizing:** each handle works along the element's own sides. The side or corner opposite the handle stays where it was on screen when the drag started (`turned_resize_origin`), measured from the start, so nothing drifts.
  - **The turn handle** sits on a short stem above the top edge's middle. Dragging it turns the element to the mouse's angle around its center. With Shift held, it turns in 15° steps. Without Shift, it snaps to 0°, 90°, 180° and 270° when within 4°.
  - **The Angle field** (inspector, ROTATION) turns every selected element but sounds. Its arrows step by one degree.
- **Snapping (ADR-0058):** a turned element snaps, and is snapped to, by the upright box around it. A turned element's sides aren't upright, so resizing it doesn't snap. Selecting with a dragged box also uses the upright box.

## Alternatives considered

- **Turning in the shader for every element**, with each element as its own texture: this would change the output's layer model. Turning only when drawing the slide image keeps "draw once, show many times".
- **Turns in fractions of a degree:** more precise, but whole degrees are enough for slides. They are easier to type, and they keep `Frame` comparable and hashable.
- **Snapping while resizing turned elements:** their sides aren't upright, so slide edges and other elements rarely line up with them in a useful way.

## Consequences

- Importers set `rotation` to 0. ProPresenter's rotation isn't imported yet.
- A turned text box's text that would reach past its box is cut at the box.
