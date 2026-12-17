# 0004 — One local database, and OpenPresenter's files

- **Status:** Accepted

## Decision

### The database

One SQLite file, `openpresenter.db`, in the system's settings folder unless the user chose another, holds the library, designs, macros, displays and settings (`crates/database`; SQLite is compiled in, with full-text search).

- **Storage, not a channel.** Both programs open it, but each table has one writer: the output engine writes `displays`, the operator everything else. To make the other program do something, use the protocol.
- Write-ahead logging with a 2-second wait. The engine notices outside changes through `PRAGMA data_version`.
- Slides and macros are stored as JSON, so new fields can default and any SQLite tool can read them.
- Titles that match ignoring case and extra spaces are the same deck; adding one asks Overwrite, Keep both or Skip.

### Where the library is

In the settings folder, or in a folder the user chose in Settings → Library. The database can't say where it is itself, so `library-folder.txt` in the settings folder does; both programs read it (`crates/database/src/place/`). The library always has a folder of its own there, `OpenPresenter Library`, because OpenPresenter deletes files it doesn't know from the media folder.

Moving it needs both programs closed, so OpenPresenter asks, then quits and reopens:

1. While it still runs, the media is copied to the new folder, with a progress bar. On the same drive it is linked instead, which is instant.
2. It writes down what to do (`library-change.json`), quits and starts itself again.
3. The new copy waits until the output engine has closed, copies the database, switches `library-folder.txt`, and only then deletes the old files.

A move cut short at any point leaves a whole library in the old or the new folder. If the folder already has a library, the user chooses to use it or to replace it; a replaced one is kept in a folder beside it. If the chosen folder isn't there at startup, OpenPresenter asks before it opens or makes anything.

### Files

| File | Holds |
|---|---|
| `.opp` | A playlist |
| `.opd` | One deck |
| `.oplib` | A whole library, with its videos |
| `.opb` | A playlist with its videos, to take to another computer (read-only: opening one makes a new, unsaved playlist) |

All four share one container (`crates/presentation-file`): 8 bytes naming the type, a format version, a section table, then the sections.

- The data is `postcard`, compressed with Brotli. Pictures, sounds and videos are sections of their own, stored as they are, because they are compressed already (Brotli gains 1–2% on video).
- Pictures and sounds are inside every file. Videos are only in `.oplib` and `.opb`: a playlist is saved often, and copying gigabytes each time would be too slow.
- Videos are copied in and out a piece at a time, on a background thread.
- Every file is written under a temporary name, then renamed, so a crash never leaves half a file.

### Versions

For 1.0 the database is at **version 1**, and the files and the protocol at **version 2**. Nothing from the pre-releases is converted. A pre-release database is renamed aside at startup and the library starts empty, and files at version 1 are refused with a message. (Gradients, lines and text effects came after version 1. The files needed a new version for them; the database didn't, because JSON lets new fields default.) **From 1.0 on, everything a released version saved must keep opening**: a new format or schema comes with code that reads or upgrades the older ones, and its fixtures are added beside the old ones, never in place of them.

### Autosave and recent files

- **Autosave** (on, every 15 seconds) writes the open playlist to its own file in the background, when it has unsaved changes and its folder is there. A never-saved playlist isn't autosaved.
- **Open Recent** lists the last 10. A missing file stays listed, since its drive may come back. The playlist open at quit opens again at the next start.

## Why not

- **One file per song:** the owner wants one library inside the app, moved by export and import.
- **ZIP:** no Brotli, and a heavy crate for few of its features.
- **JSON in the files:** 20 to 40% larger.
- **A hidden recovery copy for unsaved playlists:** the owner chose not to.

## Watch out

- `postcard` stores no field names: **any change to a type saved in files is a new format version.**
- The database is the only copy of the library; exporting is the backup.
- A library on a network drive, or in a folder that syncs, is for one computer at a time: SQLite's write-ahead log can't be shared between computers.
