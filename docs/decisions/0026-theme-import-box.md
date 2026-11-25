# 0026 — A theme's import box, and importing songs with a theme

- **Status:** Accepted (refined by ADR-0027: the import box shows "Text" and can't be typed into, the theme sets the lines, and the theme is chosen from a dropdown with a preview)
- **Date:** 2026-11-24
- **Phase:** 8
- **Builds on:** ADR-0025 (themes)

## Context

Themes (ADR-0025) are designed in the Overlays tab, each as one slide. The owner described how text imports use them:

- A theme's text box gets a **Config** section, above its other settings, with a checkbox: **Receive text input from import**.
- When it is checked, a number field asks **how many lines** of text the box holds.
- **Only one box per theme** can have it.
- When songs are imported from `.txt`, the user **picks a theme**, or none. Each slide then copies the theme's look, with the song's text in that box. With no theme, the import works as before (ADR-0022).

## Decision

- **Model:** `TextBox::import_lines: Option<u32>`. `Some(lines)` makes the box the theme's import box, holding that many lines per slide.
  - It lives on the box itself, so moving layers, deleting, undo, and copy and paste all keep it right. A separate "element number" stored on the theme would go stale.
  - `Design::import_box` finds the box. `Design::slide_with_text` makes a copy of the theme with the text in that box. The text takes the box's own style: the sample's styled parts are dropped, and the copy is no longer an import box.
- **File format 8 and protocol 8**, since text boxes have a new field. The database stores slides as JSON, where the new field defaults to `None`, so saved decks keep working. Format-7 files aren't converted (no converters before 1.0).
- **Editor:** the **Config** section appears when one text box of a theme is selected. Checking the box sets its lines to the Settings → Deck "Lines per slide" value, and turns the setting off on the theme's other text boxes. **Lines** is 1 to 8, like that setting.
- **Import:** when any theme has an import box, importing `.txt` files (menu or drop) first asks **"Import with a theme?"**, listing **No theme** and those themes. The last choice is offered first next time.
  - With a theme, the song is split into slides of at most the box's lines, at the theme's aspect ratio.
  - Each slide is the theme's slide with that text in the import box. It keeps its section label and whether it is disabled.
  - The deck's other defaults (fade, Title slide) still come from Settings → Deck. The Title slide is themed too.
- **Test sample:** the SongSelect-style test file is now a song made up for the tests. The earlier sample wasn't public domain, as the owner pointed out.

## Alternatives considered

- **The import box's number stored on the theme:** it goes stale when layers move or elements are deleted, and needs fixing everywhere the editor changes elements.
- **A theme setting in Settings → Deck instead of asking:** the owner asked to pick the theme when importing.

## Consequences

- Format and protocol 8.
- A theme with no import box isn't offered when importing.
- PowerPoint imports (part 4) can use the same import box later.
