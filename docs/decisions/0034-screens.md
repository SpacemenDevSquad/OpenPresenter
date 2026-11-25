# 0034 — Screens: designs in the Overlays tab, chosen per display

- **Status:** Accepted (set up only; what a screen does comes next)
- **Date:** 2026-11-24
- **Phase:** 8 (part 5)
- **Builds on:** ADR-0024, ADR-0025

## Context

Per-screen looks are the last part of Phase 8. The owner asked to **set screens up first**, and will explain the vision after:
- **Screens** in the Overlays tab work **almost the same as Themes**.
- A screen will give a **filter or different look** to what a display shows.
- **Settings → Displays** gets a dropdown on each display to choose **one of the screens**, or **Default**, which outputs what OpenPresenter has always output.

## Decision

- **Model:** `model::Screen` is another name for `Design` (one slide, a name and a size), like props and themes. It becomes its own type once screens get settings of their own.
- **Database, schema 10:**
  - `screens` and `screen_images`, exactly like themes. Pictures on screens are kept the same way.
  - `display_screens (display, screen_id)`: the screen each display uses, by the display's name. **The operator writes it.** The output engine owns the `displays` table, and ADR-0008 allows one writer per table.
  - A display with no row uses **Default**.
  - Deleting a screen removes its rows (`ON DELETE CASCADE`), so its displays go back to Default.
- **Overlays tab:** the **Screens** list replaces "coming soon". It works like Themes: **+** ("Screen 1", "Screen 2"…), name, aspect ratio, and copy, paste, duplicate and delete (only within Screens). Text boxes on a screen have no Config section; that is for themes.
- **Settings → Displays:** each added display has a **Screen** dropdown: **Default**, then the screens in Overlays order. Choosing one saves it. The list is read again whenever the Displays page opens, so it follows changes made in the Overlays tab.
- **What the output shows is unchanged:** a display with a screen still shows what it always has, until the owner explains what a screen does. Nothing new goes over the protocol, and files are unchanged.

## Consequences

- Database schema 10. Older databases are upgraded in place, with nothing lost.
- What a screen does to its display is designed next with the owner. It will likely need protocol changes, since the output engine draws displays.
