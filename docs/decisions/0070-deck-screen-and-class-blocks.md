# 0070 — Deck, screen and class blocks

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 7)

## Context

The owner asked for more blocks:
- **forward / back X decks** (Slides): move by whole decks in the playlist.
- **set display X to screen X**: change a display's screen.
- **set class X text boxes to Y**: make screens' text boxes with a class name show other text.
- **hide / show class X elements**: hide or show screens' elements with a class name.

The screen and class blocks go in a new **Screens** category, in dark purple. Other changes asked for at the same time:
- the **Output** category is renamed **Props**, and keeps its green blocks, black and clear screen included;
- palette blocks are **centered** in the palette;
- palette blocks show their **tooltips** too.

The owner chose:
- **Screen changes are remembered**, as in Settings → Displays.
- **Deck blocks do nothing** when no slide is live.
- **Class changes are temporary:** they aren't saved, they show on the outputs but not in the editor, and they are gone when OpenPresenter restarts.

## Decision

- **Model:** `Block` gets `ForwardDecks { decks }`, `BackDecks { decks }`, `SetScreen { display, screen }`, `SetClassText { class, text }`, `HideClass { class }` and `ShowClass { class }`. A screen choice is `ScreenChoice::Default` or a screen's id. No database change: the blocks are stored as JSON with the macro.
- **Deck blocks:** they go to the first slide that can go live of the deck that many decks away from the live one (`run::deck_target`, tested). They skip dividers and decks with no slide that can go live, stop at the first or last deck, and do nothing when nothing is live.
- **The screen block:** it does what the display's Screen dropdown in Settings does (`set_screen_of`): it saves the choice and sends the displays' screens. Its menu lists "Default", then the screens.
- **Class blocks (protocol version 26):**
  - **Commands:** `SetClassText { class, text }` and `SetClassHidden { class, hidden }`.
  - **In the output engine (`classes.rs`, tested):** it keeps the screens as the operator sent them, plus the changes made by class. It draws each display with its screen's elements changed: text boxes of a class show the new text (instead of another slide's), and hidden classes are hidden. Elements without a class are never touched.
  - **Temporary:** nothing is saved; a restart of the output engine clears the changes.
- **Typed values:** a block can take text as well as numbers, in a white oval. Typing works in either of a block's two places; "set class X text boxes to Y" has two text boxes.
- **Palette:**
  - **Categories:** Events, Slides, **Props** (was Output; every green block), **Screens** (dark purple, #5B2A86) and Logic.
  - **Centered:** each block is centered in its row.
  - **Tooltips:** each palette block has its tooltip on top, so the palette's own touch area doesn't hide it.

## Consequences

- Protocol version 26.
- The operator's editor and preview show screens without the class changes, as asked.
