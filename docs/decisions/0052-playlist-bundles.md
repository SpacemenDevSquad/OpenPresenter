# 0052 — Playlist bundles (`.opb`)

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 3: export a playlist with its videos)
- **Builds on:** ADR-0037 (videos aren't inside `.opp` files), ADR-0050 (videos in library files)

## Context

A playlist file (`.opp`) carries its pictures but only refers to its videos, which stay in the media folder. To take a whole service to another computer, the owner asked for **File → Export → OpenPresenter Bundle (.opb)**: the playlist with its videos.

The owner decided:
- A bundle is **read-only**. Opening one makes a **new playlist with no file**: it must be saved (as `.opp`) by hand.
- A video that is **missing** when exporting is **named in a warning**; the user can export without it.
- Bundles **don't appear in File → Open Recent** and aren't reopened at startup (they have no file once open).

## Decision

- **`.opb`**: the container of ADR-0006 with its own magic, `OPENPBND`. It holds a `model::Presentation` (postcard, Brotli), its pictures, and its videos, packed exactly like a library's (ADR-0050: a list, then each file's bytes as they are). The library and bundle code is shared (`save_packed`, `load_packed`, `PackedFile`). File format 16, unchanged.
- **Export**:
  - First, the names of any videos missing from the video folder are shown, and the user chooses Export or Cancel.
  - Then a save dialog, suggesting the playlist's name.
  - The bundle is written in the background.
- **Opening** (File → Open, which now shows `.opp` and `.opb` files; dropping one on the window; or the command line):
  - the pictures go into the database;
  - the playlist becomes the open one with **no file**, marked unsaved, so quitting asks to save it; Save As suggests the bundle's name;
  - its videos are copied into the video folder in the background, skipping ones already there. Slides show each video as it arrives.

## Alternatives considered

- **Putting videos inside `.opp` files** — every save would copy gigabytes; playlists are saved (and autosaved) often.
- **Opening a bundle as its own file, saved back into it** — the owner wants bundles read-only.

## Consequences

- A bundle is as large as its videos; exporting and opening take as long as copying them.
- Opening a bundle again copies only videos the computer doesn't already have.

## Later changes (same step, before release)

The owner asked, after trying it:
- A playlist with **no videos** gets a warning first: a playlist file (`.opp`) holds the same. It offers **Save As .opp…**, **Export Anyway** and **Cancel**.
- Bundles are opened from **File → Import Playlist → OpenPresenter Bundle (.opb)…**. File → Open shows `.opp` files only; dropping a bundle on the window still opens it.
- The File menu's order is Import to Library, Import Playlist, Export.
