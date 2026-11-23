# 0010 — Slide elements, rectangles, Autosize and colours

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 4

## Context

After trying the first slide editor (ADR-0009), the project owner asked for these changes:

- **Colours:**
  - set by typing a hex code, applied as soon as it's complete (no "Set" button, no preset swatches);
  - or picked on a **colour wheel**, which may be our own;
  - colours may be **see-through**: the wheel has an opacity slider and hex codes can be `#RRGGBBAA`.
- **Autosize replaces Shrink to fit.** With Autosize on, the text is sized to fill its box (larger or smaller), and the font size field is disabled. Imported text and new text boxes start with Autosize **off**, at a fixed size.
- **Justify**, plus word-processor-style alignment icons instead of words.
- **"Add Element"** replaces "+ Text box". It opens a menu with Text Box and, as a first shape, **Rectangle**. A rectangle has a fill, an outline width, outline style (solid, dashed, dotted), outline colour and corner radius.
- **Layer order:** To Front, Forward, Backward, To Back.

(The same request changed the library sidebar: a click opens a song, adding moves to the right-click menu, and "No category" is gone. That needs no ADR.)

## Decision

### Model

- `Slide { elements: Vec<Element> }`, drawn in order, so later elements are on top. `Element` is either `Text(TextBox)` or `Rectangle(Rectangle)`.
- Both kinds of element have a `Frame { x, y, width, height }` in slide pixels.
- `Color { red, green, blue, alpha }` replaces `Rgb`. Its hex form is `#RRGGBB`, or `#RRGGBBAA` when it isn't solid.
- `TextStyle.autosize` replaces `shrink_to_fit`. `TextAlignment` gains `Justify`.
- `Rectangle` fields:
  - `fill` (fully transparent means no fill);
  - `stroke_width`, where 0 means no outline;
  - `stroke_style`: `Solid`, `Dashed` or `Dotted`;
  - `stroke_color`;
  - `corner_radius`.
- Scaling a slide to another size scales outline widths and corner radii the same way as font sizes (by the smaller stretch).

### Versions

- The `.opp`/`.oplib` format 2 and protocol 2 haven't been released yet, so they are changed in place: the numbers stay, and the test fixtures are replaced.
- The database goes to **schema 3**. Upgrading empties the songs table again, because the owner's test songs were saved in the format-2 slide layout. Displays, settings and categories stay. Before 1.0 old data isn't converted.

### Rendering

- **Autosize** finds the largest whole size at which the text fits its box. Lyrics have deliberate line breaks, so it keeps typed lines unwrapped unless wrapping would make the text more than twice as large. With Autosize off, the text is drawn at its size, wraps (breaking long words if needed) and overflows evenly above and below.
- **Opacity:** cosmic-text ignores a colour's opacity for letters but uses it for underlines. So text is laid out opaque and `slide-render` applies the opacity to everything it draws for that box.
- **Rectangles** are drawn with `tiny-skia` paths:
  - a fill, then an outline drawn *inside* the frame, so the selection box matches what is drawn;
  - dashes are 3 × 2 outline widths, and dots are tiny dashes with round ends;
  - rounded corners are cubic curves;
  - shapes are clipped to the slide with a mask when the image has black bars.
- **Justify** uses cosmic-text's `Align::Justified`. While a box is being typed into, Slint can't justify, so the typing field is left-aligned; the slide shows it justified as soon as typing ends.

### Editor

- The **colour field** is a swatch (with a checkerboard behind see-through colours), a hex box and a wheel button. The wheel is our own, built in Slint: a hue ring drawn with a conic gradient, a white centre, and brightness and opacity sliders. Slint's `color.to-hsv()` and `Colors.hsv()` do the conversion. It looks the same on every OS and needs no native code.
- The **size field** shows the size Autosize chose (disabled). Turning Autosize off keeps that size, so the text doesn't jump.
- **Add Element** opens a menu (Slint's `ContextMenuArea.show()`). A new text box starts empty and ready to type into; a new rectangle starts in the middle, filled with the logo blue.

## Alternatives considered

| Option | Why not |
|---|---|
| The OS colour picker (NSColorPanel, Windows `ChooseColor`, GTK) | Platform code in three places, and two of them don't do opacity well. The owner was happy with our own. |
| A saturation/brightness square instead of a wheel | The owner asked for a wheel, and Slint's conic gradient makes one easy. |
| Autosize that may only shrink (the old Shrink to fit) | The owner wants text to fill the box both ways. |
| Shapes as a separate list on the slide | One ordered list is what layer order needs. |
| Convert format-2 songs in the database | Before 1.0, old data isn't converted (owner's rule). |

## Consequences

- More shapes (ellipse, line) and images become new `Element` variants that slot into the same editor: outline, handles and layer order already work for any element.
- Imported lyrics are drawn at a fixed size (10% of the slide height) and wrap. Before, text always shrank to fit; now a long verse can overflow until Autosize is turned on for its box.
- The owner's library test songs are removed once more by the schema-3 upgrade.
