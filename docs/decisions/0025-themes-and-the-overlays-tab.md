# 0025 — Themes, made like props, and the Overlays tab

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8
- **Builds on:** ADR-0024 (props)

## Context

Import themes are the owner's third Phase 8 part: the user designs how imported `.txt` songs and PowerPoints look, and imports follow that design.

After trying props (ADR-0024), the owner asked:
- **The tab is called "Overlays"**, not "Props". It holds props, themes and (later) screens.
- **Props can change their aspect ratio.**
- **Themes, for now, work the same way as props:** a list in the Overlays tab with **+**, each made as one slide with the same editor. What imports take from a theme will be designed with the owner next.
- **Putting props on screen** will be designed in the **Macros phase** (Phase 11). They will show over whatever is on screen.

## Decision

- **One model type for both: `model::Design { name, slide_size, slide }`.** `Prop` and `Theme` are names for it (type aliases). They are the same today, so there is one copy of the code. When themes get settings of their own, `Theme` becomes its own type.
- **Database schema 9:** a `themes` table and a `theme_images` table, built exactly like `props` and `prop_images` (ADR-0024). Pictures used by themes are kept the same way. `prop_images.prop_id` is renamed `design_id`, so both images tables match. The `database` crate reaches either table through `DesignKind::{Prop, Theme}` (`designs`, `add_design`, `save_design`, `delete_design`).
- **The Overlays tab** (⌘3) replaces the Props tab.
  - Props and Themes have the same sidebar list: picture and name, **+** to add ("Prop N" / "Theme N"), right-click to delete.
  - Screens still says "coming soon".
  - Each kind remembers which design was selected.
  - Each kind's list is read from the database the first time it is shown.
- **Name and Aspect ratio** sit at the top of the toolbar for the selected prop or theme. Changing the aspect ratio scales its elements to the new shape, as a deck's Aspect ratio does.

## Alternatives considered

- **Separate prop and theme types and code:** two copies of identical code. They can split once themes get settings of their own.
- **One table with a kind column:** it would mix two lists the operator never shows together. With two tables, each can change on its own later (themes will likely gain columns).

## Consequences

- Database schema 9. A version-8 database is upgraded in place, and its props and their pictures are kept (tested).
- Imports don't use themes yet. That is the next step of part 3, with the owner.
- The Phase 8 done-when list no longer includes putting props on screen. It moves to Phase 11 (Macros).
