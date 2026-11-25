# 0023 — Pictures: three stored kinds, kept in the database, cleaned up

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8

## Context

Phase 8 starts with images (the owner's first part).

The owner chose:
- **Where pictures go:** image **elements** on slides, not a separate background picture. A full-slide picture is an element sized to the slide.
- **Stored kinds:** only **SVG**, **animated GIF** and **WebP**. Everything else is converted to WebP, and **all unnecessary metadata is stripped**.
- **Size:** photos larger than **4K** are shrunk once when added.
- **Quality:** WebP is lossy at **quality 85**. Graphics are also tried lossless and the smaller file is kept, because lossless WebP of the owner's photo samples was 3× bigger than the JPEG, while lossy was 30% smaller.
- **HEIC:** read with **the computer's own decoder**; where there is none, the import says so.
- **Animated GIFs** show their **first frame until Phase 9** (video).
- **Files stay self-contained:** `.opp`, `.opd` and `.oplib` carry their pictures.
- **No orphans:** pictures must be **removed when nothing uses them**. For example, a playlist opened and closed without adding its decks to the library must leave nothing behind in the database.
- **New dependencies** (approved): `image`, `webp` (libwebp), `resvg`/`usvg`.

The whole presentation is sent to the output engine on every edit, so the pictures themselves can't travel with it.

## Decision

### Converting (`crates/media`)

**Stills** (PNG, JPEG, single-frame GIF, BMP, TIFF, WebP, ICO, HEIC):
1. Turned upright (EXIF orientation).
2. Shrunk (never enlarged) to fit 3840 × 2160, either way round.
3. Encoded with libwebp, lossy at quality 85. A picture with at most 4,096 colors is also encoded lossless, and the smaller file wins.

The new file holds only pixels.

**Animated GIFs** are rewritten with the `gif` crate. Only frames, timing, placement, palettes and the repeat count are kept; comments and other extensions are dropped.

**SVGs** are rewritten by `usvg`:
- no metadata, comments or editor namespaces;
- text becomes shapes (with the computer's fonts), so a drawing looks the same everywhere.

**HEIC:**
- On macOS, the system's `sips` tool converts it to PNG, which then goes the still route.
- On Windows and Linux it is refused for now, with a message to export it as JPEG or PNG.

### Naming

- A picture's name (`ImageId`) is a 128-bit FNV-1a fingerprint of its stored bytes, written as 32 hexadecimal digits.
- The same picture added twice is stored once.
- It is a name, not a security check. A file whose picture doesn't match its name is reported as damaged.

### Where pictures live

- **The database (schema 7):**
  - an `images` table, which **the operator writes and the output engine reads**, the same rule as ADR-0008;
  - `deck_images`, which records which pictures each library deck uses. It is updated when decks are added or saved, and removed with them.
- **Over the protocol (version 6):** slides carry only picture names. The output engine's renderer reads the pictures from the database, on its own connection, waiting up to 2 s if the operator is writing.
- **Files (format 6):** the container gets a second section, `KIND_IMAGES`, holding the pictures the data uses. It is stored as-is, since the pictures are already compressed.
  - Opening a file or importing a deck or library stores its pictures first.
  - Saving or exporting gathers the pictures in use from the database.

### Cleaning up

`Database::remove_unused_images(in_use)` deletes every picture that no library deck uses and that isn't in `in_use`. `in_use` is everything the operator has open:
- the playlist and the library deck being viewed;
- their undo histories;
- the clipboard.

The operator runs it:
- when a playlist is opened, replaced (File → New, a ProPresenter playlist) or closed (quit);
- after library decks are deleted or the library is cleared;
- when adding decks to the library ends or is cancelled (pictures of skipped decks);
- once at startup, after the output engine says what it is showing (leftovers from a crash).

### Drawing

`slide-render`:
- decodes WebP and GIF (the first frame) with `image`, and draws SVGs with `resvg` at the size they are shown;
- keeps up to 48 decoded pictures;
- draws each picture stretched to its frame, on its background and under its outline, with rounded corners if set;
- shrinks pictures smoothly first when they are drawn at less than half their size (thumbnails of 4K photos).

A picture that can't be found is left out and logged.

## Alternatives considered

| Option | Why not |
|---|---|
| Send pictures over the protocol | Megabytes on a connection that carries the whole presentation on every edit; or a new "add image" command whose pictures would still need cleaning up on the output side. |
| A shared media folder of picture files | The owner's worry: orphaned files. The database makes keeping and removing pictures one place and transactional. |
| Lossless WebP only (no C dependency) | Photos about 3× larger than JPEG. |
| Bundle libheif for HEIC | LGPL C code with HEVC patent questions; the owner chose the OS decoders. |
| A cryptographic hash (SHA-256) for names | Another dependency for no real gain: names aren't a security boundary. |

## Consequences

- Phase 9 can play animated GIFs, since they are stored whole.
- HEIC needs a decoder on Windows (WIC, with Microsoft's HEIF extension) and Linux (libheif) later.
- The library database grows with pictures, but only pictures something uses stay.
