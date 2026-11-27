# 0067 — Macro symbols, and pinned macros in the Show tab

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 4)

## Context

The owner asked for:
- **Symbols:** every macro gets a symbol, chosen from a set list, so macros are quick to find.
- **Pinning:** right-click → **Pin This Macro** shows the macro in the Show tab's **Macros** area, which has said "Coming soon" since Phase 3.
- **An empty Macros area:** with nothing pinned, it offers an **Add a Macro** button that opens the Macros tab.

The owner chose:
- **drawn icons**, the same on every computer, rather than emoji;
- the symbol (and name) is **asked for when the macro is created**, and **Change Symbol…** changes it later;
- pinned macros show as a **grid** of buttons or a **list**, chosen in a new **Settings → Configuration → Macros** section, grid by default.

## Decision

- **Model:** `Macro` gets a `symbol` (`MacroSymbol`, 24 kinds, Star by default) and `pinned`. The symbols are Play, Pause, Stop, Next, Back, Music, Microphone, Speaker, Mute, Light, Star, Heart, Cross, Book, Clock, Bell, Megaphone, Camera, Video, Picture, Sun, Moon, Flag and Lightning. The window refers to each by its place in `MacroSymbol::ALL`.
- **Database (schema 18):** `macros.symbol` (the symbol's name, such as "Star") and `macros.pinned`. Existing macros become Star, not pinned. The pinned layout is the `macros.pinned_layout` setting ("grid" or "list").
- **Icons (`ui/symbols.slint`):** each symbol is a line drawing in a 24-unit square, drawn by the window, so it looks the same everywhere and needs no font or image files.
- **Creating a macro:** **+** opens a dialog with a name (a free "Untitled Macro" name to start with) and the symbols, eight to a row. **Create** makes it and opens it. **Change Symbol…** opens the same dialog for an existing macro, so its name can change there too.
- **The macro list:** each row shows the macro's symbol, then its name, and a small pin when it is pinned. Its right-click menu has Pin This Macro (or Unpin This Macro), Change Symbol…, Rename, Duplicate and Delete…. A duplicate isn't pinned.
- **The Show tab's Macros area:** the pinned macros, in list order.
  - As a **grid:** square buttons with the symbol above the name, as many to a row as fit.
  - As a **list:** a row per macro, its symbol then its name.
  - With none pinned: an **Add a Macro** button that opens the Macros tab.
  - Clicking a pinned macro does nothing yet: macros don't run.
- **Loading:** macros are now read when the app starts (a few small rows), because the Show tab shows the pinned ones right away. The Macros tab still opens its first macro only when it is first opened.

## Alternatives considered

- **Emoji:** colorful and many, but different on each system, and some Linux setups have no emoji font.
- **A symbol picked later, by clicking the symbol in the list:** the owner preferred being asked when the macro is made.

## Consequences

- Database schema 18. No file format or protocol change.
- Pinned macros will run when clicked once blocks can run (a later step).
