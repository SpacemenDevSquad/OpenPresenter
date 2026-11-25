# 0035 — What a screen shows: Hide slide, slide text in text boxes, class names

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8 (part 5)
- **Builds on:** ADR-0034

## Context

The owner's first use for screens: a **rear (confidence) projector**. The worship team needs the lyrics, not the graphics. They asked for:
- A setting in the SCREEN section to **hide all elements of the live slide** on displays using that screen.
- A **Config** section for a screen's text boxes, which can show **all the text of the current, previous or next slide**, even when that slide's text is split between several text boxes.
- A **class name** for each element of a screen (text boxes, pictures, shapes), for macros in Phase 11.

The owner's choices: class names on **screens only**, and a screen's elements drawn **on top of** the live slide.

## Decision

- **Model:**
  - `Design::hide_slide` (screens only).
  - `TextBox::text_source`: `Option<TextSource>`, one of `CurrentSlide`, `PreviousSlide` or `NextSlide`.
  - A `class` string on every element type.
  - `Design::screen_view(slides, index, size)` builds what a display shows: the live slide (unless Hide slide is on), then the screen's elements on top, scaled to the deck's size. A text box with a text source shows that slide's text (`Slide::text`, every text box one after another), in its own style.
  - Previous and next skip disabled slides, as Next and Previous do in the show. With no such slide, the box is empty.
- **Database schema 11:** `screens.hide_slide`.
- **Protocol 10:** `Command::SetScreens { screens }`, each `DisplayScreen { display, screen }` with the whole screen.
  - The operator sends it after connecting (an empty list first, so a restarted output engine starts clean). It sends it again whenever a display's choice changes, or a screen is saved or deleted.
  - Pictures on screens are read from the database, as for slides. The database stays storage, not a channel (ADR-0008).
- **Format 10:** text boxes and shapes carry the new fields.
- **The output engine:**
  - It keeps the distinct screens and which display uses which. Its image cache is keyed by presentation version, slide, size **and look**, so displays sharing a size and a screen still share one image ("draw once, show many").
  - The drawing thread builds the screen view before drawing.
  - When screens change, the cache is emptied, and each window cuts to its new look once it is drawn.
  - Clear and black are black on every display.
- **The operator:**
  - The SCREEN section has **Hide slide content**.
  - On a screen, one selected element shows a **Config** section: **Text** (Its own text, Current slide, Previous slide, Next slide) for text boxes, and **Class** for every element.
  - A box with a text source shows "Current slide" (or Previous or Next) in the editor, so it can be styled, and can't be typed into.
  - The Show tab's output preview draws the previewed display's screen too.

## Consequences

- Format 10, protocol 10, schema 11 (older files aren't converted before 1.0).
- Each extra screen in use costs one more image per prepared slide and size. Displays without a screen cost nothing extra.
- Class names do nothing yet; Phase 11 (Macros) will use them.
