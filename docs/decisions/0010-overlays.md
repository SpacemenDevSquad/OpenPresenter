# 0010 — Overlays: props, themes and screens

- **Status:** Accepted

## Decision

The **Overlays tab** makes three kinds of **design**. Each is one slide with a name and an aspect ratio, made in the same editor, and kept in the library so every service can use it. In code they are one type, `model::Design`. A copy pastes only into its own kind.

**Props** are put over whatever is showing (a logo, a lower third) by a click in the quick menu on Show, or by macros (0014). The quick menu puts a prop on every display; one that is on any display is lit, and a click takes it off all of them. Deleting a prop takes it off too. They stay through slide changes, fade on and off over their own time (500 ms by default), and hide while their display is black. The output engine draws them as separate layers, so they don't fade with the slides. A video on a prop shows its placeholder.

**Themes** say how imported lyrics look.

- One text box per theme is the **import box** and receives the text. Its **Lines** setting decides how many lines go on a slide. It shows "Text" once per line and can't be typed into.
- Importing text offers the themes, with a preview of a middle slide.
- **Apply Theme…** gives existing slides a theme's look. Everything but their text, label and disabled state is removed, after a warning; undo brings it back.

**Screens** give a display its own view, such as a confidence monitor. Settings → Displays picks one per display, or Default.

- A screen's elements are drawn over the live slide. **Hide slide content** leaves out the chosen kinds (text, shapes, images, videos).
- A screen's text box can show the **current, previous or next slide's text**, skipping disabled slides.
- A screen can have its own fade time. It replaces the deck transition's time; the kind and direction stay the deck's.
- Its elements can have a **class** name, which macros use to change their text or hide them.

Screens reach the output engine through the protocol (`SetScreens`). Images are cached per slide, size and screen, so displays that look the same share one, and Default costs nothing extra.

## Why not

- **Props inside playlist files:** they would have to be made again for each service.
- **A separate editor for designs:** it would drift from the slide editor.
- **Props drawn into the slide:** every slide redrawn for each change, and no fade of their own.

## Watch out

- What macros change by class is temporary: it shows only on the outputs, and is gone when the output engine restarts.
- Pasting an import box where one exists turns the copy into an ordinary text box, so a theme never has two.
