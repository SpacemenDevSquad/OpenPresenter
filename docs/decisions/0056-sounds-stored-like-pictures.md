# 0056 — Sounds are stored like pictures; a bigger sound icon

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 5)
- **Changes:** ADR-0055 (sounds were kept like videos)

## Context

After trying sounds on slides, the owner asked:
- The sound icon should be about **2.5 times bigger**.
- Sounds should be **stored like pictures**:
  - even though their files are in the media folder, a sound nothing uses (no library deck, nothing in the playlist) should be **deleted**;
  - sounds should go **inside `.opp` files**, as they are small;
  - `.opb` bundles are only for carrying **videos** with a playlist.

## Decision

- **The icon** is 240 slide pixels square (was 96). It is always drawn and selected at that size (`AudioBox::icon_frame`), even for sounds saved when it was smaller (library decks keep their old frames); only its corner is where it was.
- **File format 18:** a sounds section (kind 5) holds each sound's record and bytes, stored as they are (AAC is compressed already), in **`.opp`, `.opd` and `.oplib`** files, as pictures are. Opening one puts its sounds back into the media folder and the database (a sound still waiting to be converted converts then).
  - Bundles hold their playlist like a `.opp` (sounds inside) plus the videos.
  - Library exports pack only videos as video sections.
  - Sound files are read on the background thread for autosave, library and bundle exports.
- **Cleanup:** whenever unused pictures are removed (closing or opening a playlist, quitting, starting), sounds are too (`Database::remove_unused_sounds`). One goes when no library deck, prop, theme or screen uses it and the operator doesn't have it open: not the playlist, the viewed deck, their undo history, the clipboard, or designs. Sounds being converted stay. Their records and files are deleted; videos are never removed this way (ADR-0040).
- The bundle's "no videos" warning and "missing videos" list count videos only (`model::videos_used`).

## Alternatives considered

- **Sounds in bundles only, like videos** — the owner asked for them to travel like pictures; they are small.
- **Keeping old icons small** — library decks would show both sizes; the icon size is now fixed when drawn.

## Consequences

- Format 18.
- A sound added to a playlist that is then closed without saving is deleted, as a picture would be.
- `.opp` files with sounds are larger (about 1 MB a minute of sound).
