# 0033 — Only an installed app can be chosen to draw PowerPoint slides

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8 (part 4)
- **Builds on:** ADR-0031

## Context

ADR-0031 let the user choose PowerPoint or LibreOffice in Settings → Deck even when it wasn't installed, and quietly used the other one instead. The owner asked:
- Choosing an app that **isn't installed** shows a **pop-up saying so**, with a **link to install it** and **Cancel**. Then the box **goes back** to the installed app.
- With **neither installed**, the box shows **"No target"**. Choosing either app asks to install it, then the box goes back to "No target".
- **"No target" can't be chosen** as a setting.

## Decision

- When the Deck settings page opens, OpenPresenter checks which apps are installed (never at startup) and fills the **Drawn by** box:
  - **One or both installed:** "PowerPoint", "LibreOffice". It shows the saved choice if that app is installed, otherwise the installed one.
  - **Neither installed:** "No target", "PowerPoint", "LibreOffice", showing "No target".
- **Choosing an app:**
  - If it is installed, it is saved.
  - If not, a warning ("LibreOffice isn't installed") offers **Get LibreOffice** (or **Get PowerPoint**), which opens its download page, and **Cancel**. Nothing is saved, and the box shows what it showed before.
  - Choosing "No target" changes nothing.
- The note beside the box says which apps are installed.
- An import still uses the other app if the saved one has been uninstalled since (ADR-0031), and with neither installed it shows ADR-0030's error.
- The box's logic is two small functions (`engine_choices`, `engine_named`) with tests. A chosen entry is read by its name, not its place: an app installed while the page is open changes the list, since "No target" goes away.

## Consequences

- The setting can never name an app that isn't installed at the time it is chosen.
