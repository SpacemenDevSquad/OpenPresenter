# 0010 — Overlays: props, themes and screens

- **Status:** Accepted

## Decision

The **Overlays tab** makes three kinds of **design**. Each is one slide with a name and an aspect ratio, made in the same editor, and kept in the library so every service can use it. In code they are one type, `model::Design`. A copy pastes only into its own kind.

**Props** are put over whatever is showing (a logo, a lower third) by a click in the quick menu on Show, or by macros (0014). The quick menu puts a prop on every display; one that is on any display is lit, and a click takes it off all of them. Deleting a prop takes it off too. They stay through slide changes, come on and go off with their own transition (a half-second fade by default; None, Fade, Card, Wipe, Push or Confetti, with a time and, for some, a direction; going off plays it backwards), and hide while their display is black. Block isn't offered: it turns one slide into another, and a prop has nothing to turn from. The output engine draws them as separate layers, so they don't change with the slides. A video on a prop shows its placeholder.

**Themes** say how imported lyrics look.

- One text box per theme is the **import box** and receives the text. Its **Lines** setting decides how many lines go on a slide. It shows "Text" once per line and can't be typed into.
- Importing text offers the themes, with a preview of a middle slide.
- **Apply Theme…** gives existing slides a theme's look. Everything but their text, label and disabled state is removed, after a warning; undo brings it back.

**Screens** give a display its own view, such as a confidence monitor. Settings → Displays picks one per display, or Default.

- A screen's elements are drawn over the live slide. **Hide slide content by type** leaves out the chosen kinds (text, shapes, images, videos, live inputs). **Hide slide content by class** leaves out the slide's elements whose class is in the screen's list, exactly as typed, as macros match classes; the rest of the slide still shows. An element is left out if either one hides it. **Override slide transitions** gives the screen a transition of its own (any of the deck's kinds), used for every slide change on its displays, to black too, instead of the slides' and decks'; props keep theirs. It is the design's `transition`, which on a prop is how the prop comes and goes.
- A screen uses the deck's transition, at the deck's time: displays change together.

Every element's sections in the editor end with **Config**, on slides, props, themes and screens alike: its class, and what a text box shows.

- An element's **class** name lets macros change its text or hide it, on the live slides, props and screens. Only the slides and props it changes are drawn again.

- Any text box can show the **current, previous or next slide's text**, skipping disabled slides. The output engine fills it in when drawing. A prop showing one is drawn again only when those words change.
- A text box can show a **timer** (ADR-0014), optionally in another color once a timer that keeps counting is past zero. The operator sends every timer's text when any changes, about once a second while one runs.
- Or **Song info**: the live slide's song details, one to a line: the author, "© " and the copyright, "CCLI Song # " and the number, and "CCLI License # " and the church's license number from Settings → Deck. Missing ones are left out, and a deck without details shows nothing. The decks' details reach the output engine with the playlist; the license number comes in its own message (`SetCcliLicense`), and changing it redraws the slides.
- Or the **current time**, in the computer's time zone or a chosen one (searched by any part of its name), as AM/PM or 24HR, with or without seconds. The output engine reads its own clock, so this needs no messages. It wakes each second only while something shown has a clock, and redraws only what changed: about 0.1 ms per tick for a 300-slide presentation on an M1 Pro, plus drawing that one slide.

Screens reach the output engine through the protocol (`SetScreens`). Images are cached per slide, size and screen, so displays that look the same share one, and Default costs nothing extra.

## Why not

- **Props inside playlist files:** they would have to be made again for each service.
- **A separate editor for designs:** it would drift from the slide editor.
- **Props drawn into the slide:** every slide redrawn for each change, and no fade of their own.

## Watch out

- What macros change by class is temporary: it shows only on the outputs, and is gone when the output engine restarts.
- Pasting an import box where one exists turns the copy into an ordinary text box, so a theme never has two.
