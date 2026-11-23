# 0013 — Deck settings, deck defaults and selecting several elements

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 4

## Context

The project owner asked for:

- An **All caps** option for text boxes.
- **Tabs in the editor's toolbar:**
  - **Deck**, for settings of the whole deck: its aspect ratio and a **fade time** for moving between its slides;
  - **Slide**, for adding and changing elements.
- **A background colour and an outline** (width, style, colour) for text boxes, like rectangles have.
- **Selecting several elements** with ⌘-click or by dragging a box, then changing what they have in common all at once.
- **Global defaults** for a new deck's aspect ratio and fade time, in **Settings → Deck**.

The owner chose:
- **The aspect ratio is per deck**, not per playlist, and a library deck keeps its size when added to a playlist.
- **The fade into a slide is that slide's deck's fade.**
- **Settings that differ** between the selected elements show as "Mixed".
- **Several selected elements move together.** Resize handles appear only for one.

## Decision

### Model

- `Item` gains `slide_size` and `fade_ms: Option<u32>`. `Presentation.slide_size` is removed.
- `LibraryDeck` gains `fade_ms`, and `to_item()` / `from_item()` keep the size and fade with no rescaling.
- `None` means `DEFAULT_FADE_MS` (500 ms, the old fixed fade). Fades are limited to 10 s, and 0 is a cut.
- `TextStyle.all_caps`: what's typed is kept as typed and drawn in capitals (`TextBox::shown_text`).
- `TextBox` gains the rectangle's `fill`, `stroke_width`, `stroke_style`, `stroke_color` and `corner_radius`, read and written together for any element through `Element::outline()` / `set_outline()`.
- **The new fields have serde defaults**, so decks saved in the database as JSON by earlier test builds still load. `.opp`/`.oplib` format 2 and protocol 2 are still unreleased and change in place; their fixtures are replaced.

### Database (schema 5)

- `decks` gains a `fade_ms` column; existing decks get none, so they use the default fade.
- Nothing is removed.
- `save_deck` stores a deck's slides, size and fade together.

### Defaults for new decks

- Stored in the settings table (`deck.default_slide_size`, `deck.default_fade_ms`) and shown in **Settings → Deck**.
- They are **copied into each deck when it is made** (New Deck, Import Text to Library). Changing them later leaves existing decks alone.

### Output engine

- It keeps each slide's deck size and fade beside the slides.
- Slides are drawn at their own deck's shape, with black bars as needed.
- A crossfade into a slide uses that slide's deck's fade. A fade to black uses the default.

### Rendering

- Every element draws its fill and outline first; a text box then draws its text on top.
- While a text box is being typed into, only its text is left out of the drawing; its background stays.

### Editor

- **Selection is a set of elements:**
  - a plain click selects one (or keeps the selection if the element is already part of it, so a drag moves them all);
  - ⌘/Shift-click adds or removes one;
  - dragging on an empty part of the slide draws a box, and every element it touches is selected (⌘/Shift adds to the selection).
- **Settings shown for several elements:**
  - Text settings appear when all selected elements are text boxes. Background and outline appear for any selection.
  - A setting that differs shows empty (an empty combo box, an unlit toggle, an empty colour field), and a note lists which ones differ.
  - Changing a setting sets it on every selected element.
  - Layer buttons move the selected group together, keeping its internal order. Copy, paste, duplicate and delete work on all of them.
- **Two toolbar tabs** in the same style as the other tabs:
  - **Deck**: aspect ratio and a fade slider (0–10 s, tenths);
  - **Slide**: everything else.

## Alternatives considered

| Option | Why not |
|---|---|
| Aspect ratio per playlist (as before) | The owner wants it per deck. |
| The fade of the deck being left | The owner chose the deck being shown. |
| Show the first element's value when they differ | The owner chose "Mixed". |
| A group box with handles to scale several elements | More work; the owner chose moving together only. |
| Empty the library again for the new fields | Serde defaults keep it, at no cost. |

## Consequences

- Playlists can mix 16:9 and 4:3 decks, and the projector shows each at its own shape.
- Changing Settings → Deck never rewrites existing decks.
- The editor's code now treats selection as a list everywhere, which future element kinds (images, video) will use too.
