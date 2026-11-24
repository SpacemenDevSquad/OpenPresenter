# 0020 — Deck files (.opd)

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 6

## Context

The owner wants to share single decks between computers and churches:
- right-click a library deck → **Export**;
- **File → Import to Library → OpenPresenter Deck…**;
- dropping deck files on the window.

`.opp` files hold whole playlists, and `.oplib` files whole libraries.

## Decision

- A new file type, **`.opd`**, uses the container of ADR-0006: magic `OPENPDCK`, the shared format version (5), and one Brotli-compressed postcard section holding a `model::LibraryDeck`. That is the title, category, slide size, fade, song details and slides, styled parts and labels included.
- **Export** writes it atomically, named after the deck (characters file systems refuse become dashes).
- **Import** asks for a category, with Overwrite / Keep both / Skip for titles that already exist, like the text and ProPresenter imports. The category stored in the file isn't used, because the importing library's categories differ. Dropped `.opd` files go the same way.

## Alternatives considered

| Option | Why not |
|---|---|
| Export a one-deck `.oplib` | A library file means "replace or merge a whole library"; a separate extension tells people (and the drop handler) what they have. |
| A text format (JSON) | Larger, and different from the other two files; the container already versions and compresses. |

## Consequences

- `.opd` follows the same format versions as `.opp` and `.oplib`. Before 1.0, files of an older format aren't converted.
