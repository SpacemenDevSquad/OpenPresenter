# 0022 — A song-aware text import (SongSelect lyrics)

- **Status:** Accepted (the Lines per slide setting is replaced by the import theme's box: ADR-0027)
- **Date:** 2026-11-24
- **Phase:** 7

## Context

Phase 7 was planned as a SongSelect import: an `import-songselect` crate for plain-text lyrics, ChordPro and `.usr` files. The owner found that SongSelect downloads lyrics as a plain `.txt` file, and asked instead for:
- a **better text import**, with no dedicated SongSelect import;
- the "SongSelect…" menu placeholder removed;
- **slides generated** automatically, with **sections** (Title, Verse 1, Chorus…);
- the **CCLI details** filled in automatically.

The owner's sample download, "Hope Of The Ages-lyrics.txt" (copyrighted, not committed), has this layout:
1. the title on the first line;
2. section headers, each followed by its lines;
3. a footer: authors, `CCLI Song #…`, `© year publisher`, SongSelect's terms-of-use line, and `CCLI License #…` (the church's license).

The owner chose:
- **Lines per slide** is a setting in Settings → Deck (default 2).
- **A Title slide** (title, authors, CCLI song number, CCLI license number) is a setting there too, on by default.
- **Sections keep the file's order;** choruses aren't repeated.

## Decision

- A new **`crates/import-text`** (one crate per import format) replaces the plain-text import that was in `presentation-file`.
- **Song lyrics** are text with section headers or a CCLI footer:
  - The first line, when it stands alone and isn't a header, is the **title**. Otherwise it is the file name, minus SongSelect's "-lyrics".
  - **Headers:** Verse, Chorus, Pre-Chorus, Post-Chorus, Bridge, Tag, Intro, Outro, Ending, Interlude, Instrumental, Refrain, Coda, Vamp, Misc, Turnaround, Hook or Breakdown. Any capitalization, optionally numbered or lettered ("Verse 1a"), with an optional colon or brackets. A header on its own names the next block.
  - Each section becomes slides of **at most N lines, split evenly** (5 lines at 2 → 2 + 2 + 1). They are labeled with the header and colored with `model::assign_preset_colors`: violet, blue, red, green in turn, never matching a neighbor. That is the same rule as ProPresenter imports; it moved into the model for both.
  - **The footer** (the last block, when it has a CCLI song line, a copyright line or a license line) sets the deck's author, copyright and CCLI number. The license number appears only on the Title slide. The terms-of-use line is dropped.
  - **The Title slide**, labeled "Title", holds the title, authors, "CCLI #…" and "CCLI License #…".
- **Any other text** imports as before: one slide per block of lines, titled after the file.
- Files are read as UTF-8; invalid bytes are replaced, not refused. A byte-order mark and Windows line endings are fine.
- **Settings → Deck** gains "Lines per slide" (1–8) and "Start songs with a Title slide". Every text import uses them: the File menu and dropped `.txt` files.

## Alternatives considered

| Option | Why not |
|---|---|
| A separate SongSelect import | SongSelect's download is a text file; one better text import covers it and any lyrics text. |
| One slide per section | Long sections make crowded slides; the owner wanted a lines-per-slide setting. |
| Repeat the chorus after each verse | The owner chose the file's order. |
| Commit the owner's sample download | It is copyrighted. A public-domain file in the same layout is committed; real downloads are checked with `OPENPRESENTER_TEXT_SAMPLES`. |

## Consequences

- ChordPro and `.usr` imports move to the features list's Future.
- Text without headers or a CCLI footer behaves exactly as before.
