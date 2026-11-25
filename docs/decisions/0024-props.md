# 0024 — Props: one-slide overlays edited in a Props tab, kept in the database

- **Status:** Accepted (the tab is renamed Overlays, props get an aspect ratio, and props share the `Design` type with themes: ADR-0025)
- **Date:** 2026-11-24
- **Phase:** 8

## Context

Props are the owner's second Phase 8 part: ready-made overlays (a logo, a lower third, an announcement) that can be put on screen and taken off quickly, over whatever is showing, like ProPresenter's props.

The owner asked for:
- **A new Props tab** between Edit and Settings that looks like the Edit tab: a left sidebar, the slide in the middle, the toolbar on the right.
- **Three left-sidebar tabs:** Props, Themes and Screens. Themes (Phase 8 part 3) and Screens (part 5) say "coming soon" for now.
- **A + button** to add a prop, which "should really just be a slide".
- **The same toolbar** as the Edit tab.

This step covers making and editing props. Putting them on screen comes next and will need protocol commands.

## Decision

- **Model:** `model::Prop { name, slide_size, slide }`, one slide each. New props are named "Prop 1", "Prop 2"… (the first free number) and are 16:9.
- **Storage:** props live in the **library database** (schema 8), not in playlist files, so every service can use them.
  - The `props` table (id, position, name, slide size, the slide as JSON like decks) is written by the **operator** (ADR-0008: one writer per table).
  - `prop_images` records which pictures each prop uses, like `deck_images`. `remove_unused_images` keeps those pictures, so a picture stays exactly as long as a deck, a prop or the operator's open work uses it (ADR-0023).
  - Props are read the first time the Props tab opens, not at startup.
- **Editing:** the Props tab is the **same slide editor** (`SlideEditor` with `props-mode`), so every element tool works on props with no second copy.
  - While the Props tab is open, the editor's slide is the selected prop's slide, and each change is saved to the database straight away, like a library deck.
  - The toolbar has no Deck tab and no slide label. In their place is a **Prop** section with the prop's **Name**.
  - Shortcuts act on elements only: a prop has one slide, so slide copy, paste and delete don't apply. ⌘Z undoes the prop's own changes (each prop has its own history while selected).
  - Pictures can be added with Add Element or dropped on the tab.
- **The list:** each prop's picture and name. Right-click → Delete Prop.

## Alternatives considered

- **Props inside playlist files:** they would have to be made again for every service. Props are set up once and reused, like the library.
- **A separate props editor:** it would duplicate the slide editor and drift from it. The owner asked for the same toolbar.
- **Several slides per prop:** the owner said a prop is a slide.

## Consequences

- Database schema 8. Older databases are upgraded in place (two new tables, nothing lost).
- Showing props on screen needs new protocol commands, which will carry the prop's slide to the output engine. Its pictures are read from the database, as for slides.
- The operator's tabs are now Show (⌘1), Edit (⌘2), Props (⌘3) and Settings (⌘4).
