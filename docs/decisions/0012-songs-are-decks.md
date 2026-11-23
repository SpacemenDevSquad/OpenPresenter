# 0012 — Songs are called decks

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 4

## Context

The project owner decided that what the app called a **song** is a **deck** from now on. A deck is any group of slides in a playlist or the library: a song, sermon notes, and later videos or slideshows. The owner asked for the rename everywhere: the UI, the docs and the code.

## Decision

- **UI and docs:**
  - "Deck" replaces "song" wherever it means a playlist or library item: "New Deck", "Library deck: …", "12 decks", and so on.
  - "Song" stays where it means music: song lyrics, CCLI SongSelect, song usage reports.
- **Code:**
  - `LibrarySong` → `LibraryDeck`, `ItemKind::Song` → `ItemKind::Deck`, `SongId` → `DeckId`, `add_song` → `add_deck`, and so on through every crate and `.slint` file.
  - The `.opp`/`.oplib` files and the protocol don't store type or field names (postcard stores positions), so they don't change.
- **Database schema 4:**
  - The `songs`, `songs_search` and trigger names become `decks`, `decks_search`, and so on.
  - The upgrade copies every row into the new `decks` table, rebuilds the search index and drops the old tables, **keeping the owner's library**. This is a rename, not a data conversion, so the "no converters before 1.0" rule doesn't apply.
  - The migrations for versions 1–3 keep the old table names, as they were written then.
- Accepted ADRs (0008–0011) keep saying "song"; they record what was decided at the time.

## Alternatives considered

| Option | Why not |
|---|---|
| Rename only the UI | The owner asked for the code too, so code and UI use the same words. |
| Empty the library in the upgrade | The data doesn't change shape; copying it is a few lines of SQL. |

## Consequences

- New contributors meet "deck" everywhere except in older ADRs and the CHANGELOG entries of released versions.
- Future deck kinds (videos, slideshows) fit the name without another rename.
