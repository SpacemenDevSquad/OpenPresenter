# 0008 — One local database for the library, displays and settings

- **Status:** Accepted
- **Date:** 2026-11-22
- **Phase:** 4

## Context

At the start of Phase 4 the project owner decided:

- **All local data lives in the app's local SQLite database**: the display setup, user settings and the library. This replaces `displays.toml` (ADR-0004). No converter for old `displays.toml` files is needed (the owner is the only user so far).
- **There is one library.** Songs get into it from text imports now, and from SongSelect and PowerPoint later, and can be added from any open presentation. Songs are organized in **categories** (one per song). The library can be searched as you type, **cleared** (after an "Are you sure?"), and **exported and imported** as whole libraries.
- Presentations stay self-contained `.opp` files (ADR-0006). A song added to a presentation is a copy.
- `rusqlite` with SQLite built in is approved.

The original Phase 4 plan (one human-readable file per song, with SQLite only as a search index) is dropped.

## Decision

### One database, shared by both apps

- One file, `openpresenter.db`, in the OS settings folder (the folder `displays.toml` used, ADR-0004).
- A new crate, **`crates/database`**, owns the file: opening it, creating and upgrading tables, and every query. It replaces the empty `crates/library` placeholder. Both apps use it.
- The **output engine** reads and writes the display setup. It keeps working if the operator crashes, as ADR-0005 requires, because it doesn't depend on the operator for its displays. The **operator** reads and writes the library and settings.
- SQLite handles the two processes: write-ahead logging (WAL) mode, a 2-second busy timeout, and foreign keys on. The output engine notices display changes made by another connection with `PRAGMA data_version`, checked in its existing once-a-second check.
- `rusqlite` with the `bundled` feature compiles SQLite into the app, so every OS gets the same version with full-text search (FTS5) and no system library is needed.

### Tables (schema version 1, stored in `PRAGMA user_version`)

| Table | Holds |
|---|---|
| `settings` | User settings as key/value text (for example whether the library sidebar is open, the last category used). |
| `displays` | Added displays: label → screen name (ADR-0004's screens). Trial displays (ADR-0007) are not stored until confirmed. |
| `categories` | Category names, unique ignoring case. |
| `songs` | Title; a *title key* (lowercase, spaces collapsed) that is unique, so "Amazing  grace" and "amazing grace" count as the same song; category (or none); the slides as JSON; all slide text joined, for searching; and when it last changed. |
| `songs_search` | An FTS5 full-text index over title and lyrics, kept in step with `songs` by triggers. |

- Slides are stored as **JSON**, not postcard, so the database stays readable with any SQLite tool and new slide fields can be added with defaults.
- A database with a **newer** schema version is refused with a clear message, never misread. Upgrades from older versions run once, at startup, inside a transaction.
- Deleting a category moves its songs to "no category"; deleting songs never touches presentations, which have their own copies.

### Searching

Search as you type: each word typed becomes a prefix search on title and lyrics ("amaz gra" finds "Amazing Grace"), ranked with titles first. An empty search lists every song in the chosen category, by title.

### Same title

Adding a song whose title key already exists asks the user (see the plan): **Overwrite** replaces the song in place; **Keep both** saves the new one as "Title (2)" (or the next free number); **Skip**.

### Library files (`.oplib`)

- Export and import use OpenPresenter's container from ADR-0006, with its own magic `OPENPLIB`, format version 1, and one section (kind 1): the whole library (categories, then songs with their category and slides), encoded with `postcard` and compressed with Brotli.
- The types are `model::Library` and `model::LibrarySong`. As with `.opp` files, changing them changes the format.
- Importing a library goes through the same same-title prompt, with "do this for all".

## Alternatives considered

| Option | Why not |
|---|---|
| One file per song plus a search index (the original plan) | The owner wants one library inside the app, with export/import for moving it. |
| Separate files for settings and displays | The owner wants all local data in one database. |
| Only the operator opens the database | After an output crash, the output couldn't restore its displays until the operator was back; and it adds protocol messages. |
| Slides stored with postcard in the database | Compact, but unreadable with SQLite tools and brittle when slide types grow. Size doesn't matter much inside a local database. |
| Database files as the export format | Ties exports to the internal schema; the `.oplib` container is versioned separately and compressed. |

## Consequences

- **The database is the only copy of the library.** Export is the way to back it up or move it. Phase 10's first-launch and crash-log work should consider automatic backups.
- SQLite's C code is compiled into both apps, which costs some build time and about 1–2 MB of binary size.
- Phase 3's `displays.toml` is no longer read. The owner re-adds displays once in Settings.
- The output engine now opens the database. If it can't, it shows nothing and logs why (as with a broken `displays.toml` before).
- ADR-0004's file format section is replaced by this ADR; its display labels, screens and hotplug behavior stay.
