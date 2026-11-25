# 0027 — The theme decides the lines; a locked import box; a previewed theme choice

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8
- **Builds on:** ADR-0026. Replaces the "Lines per slide" setting of ADR-0022.

## Context

After trying theme imports (ADR-0026), the owner asked:
- When a text box **receives text input from import**, its contents **can't be changed**. It just says **"Text", once on each line** it will hold.
- **Remove Settings → Deck "Lines per slide"**: the theme's import box decides it.
- When importing, choose the theme from a **dropdown** instead of a list, with **a small preview of how the song will look** (one of the middle slides, not the first or last), then confirm.

## Decision

- **Locked import box:** checking the box, or changing its Lines, sets its text to "Text" once per line (`TextBox::set_import_lines`). Its styled parts are dropped, so the whole placeholder shows the box's own style.
  - The box can still be moved, resized and styled, but double-clicking doesn't start typing.
  - Unchecking it leaves "Text" in the box, which can then be edited.
  - A new import box starts at 2 lines.
- **Lines per slide:** the Settings → Deck field is removed and its saved value is no longer read. With a theme, the import box's Lines decide. With **No theme**, slides get 2 lines (the old default).
- **The dialog:** a dropdown with **No theme** first, then every theme that has an import box. The last choice is offered first.
  - Below it is a **preview**: the first file's slide at `slide count / 2`, drawn in the chosen theme, with a caption ("Title: slide 5 of 9").
  - It is redrawn when the dropdown changes. The renderer draws it off the UI thread, and only the newest preview is shown.
  - **Import** confirms, **Cancel** imports nothing.
  - With no theme that has an import box, there is no dialog.

## Alternatives considered

- **Keep the setting for imports without a theme:** the owner asked to remove it. Two lines matches what the setting started at.
- **Preview every slide:** the owner asked for one small preview. A middle slide shows a typical verse, not the title or the ending.

## Consequences

- Settings → Deck no longer has Lines per slide. Older saved values are ignored.
- Imports made with No theme always use 2 lines per slide.
