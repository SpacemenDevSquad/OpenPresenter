# 0031 — Choosing the app that draws PowerPoint slides

- **Status:** Accepted (only an installed app can now be chosen: ADR-0033)
- **Date:** 2026-11-24
- **Phase:** 8 (part 4)
- **Builds on:** ADR-0030

## Context

ADR-0030 always used PowerPoint when it was installed, and LibreOffice otherwise. The owner installed LibreOffice to try it, and asked for a setting in **Settings → Deck** to choose which "engine" draws PowerPoint slides: **PowerPoint** or **LibreOffice**.

## Decision

- **Settings → Deck → PowerPoint imports → Drawn by:** PowerPoint (the default) or LibreOffice. It is saved as the setting `import.powerpoint_engine` (`powerpoint` or `libreoffice`).
- **If the chosen app isn't installed, the other one is used** (`Converter::find_preferring`), so an import still works. With neither installed, the import shows ADR-0030's error with the two download buttons.
- Beside the box, a note says which apps are installed ("Both are installed", "LibreOffice isn't installed: PowerPoint is used", …). It is looked up **when the Deck settings page opens**, never at startup, because on Windows the check runs a program (`reg query`).

## Alternatives considered

- **Refusing to import when the chosen app is missing:** the owner's error is for having neither app. Falling back keeps imports working, and the note says what will happen.
- **An "Automatic" choice:** the owner asked for a choice between the two. PowerPoint as the default behaves the same as before.

## Consequences

- Tested on macOS with the owner's own file through LibreOffice: 13 slides, 1920 × 1079, about 16 seconds (PowerPoint took about 5).
