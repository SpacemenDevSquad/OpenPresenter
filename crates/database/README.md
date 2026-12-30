# Database

The one local SQLite file, `openpresenter.db`, that keeps the library of presentations, its pictures, videos and sounds, the themes, props and screens, the macros and timers, the displays and the settings. Both programs open it, but each table has only one program that writes it. It never draws anything, and it is storage only: the two programs talk to each other through `protocol`, not through here.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what the database is for, its tables, the `Database` type and what other crates can use. |
| [`src/connection.rs`](src/connection.rs) | Opens the library, or makes a new one. Also makes several changes as one step, so a failure half way saves nothing. |
| [`src/schema.rs`](src/schema.rs) | Creates the tables, and checks which version they are. A library from a newer OpenPresenter is refused. |
| [`src/prerelease.rs`](src/prerelease.rs) | Moves a library from before version 1, or one whose tables differ from this build's, aside, so a new one can start. |
| [`src/paths.rs`](src/paths.rs) | Where the library, the media folder and its pictures', videos', sounds', fonts' and Bibles' folders, and the web files' folder, are on each system. |
| [`src/place/location.rs`](src/place/location.rs) | Says which folder the library is in: the settings folder, or one the user chose. |
| [`src/place/copying.rs`](src/place/copying.rs) | Copies a library and its media, even while it is open, and checks a backup can be restored. |
| [`src/place/change.rs`](src/place/change.rs) | Moves the library, switches to another one, or restores a backup, in steps that can be cut short. |
| [`src/place/backups.rs`](src/place/backups.rs) | Makes backups, lists them, and deletes the oldest. |
| [`src/place/removal.rs`](src/place/removal.rs) | Lists the library's and settings' own files, for uninstalling. |
| [`src/settings.rs`](src/settings.rs) | Reads and saves settings by name. |
| [`src/displays.rs`](src/displays.rs) | Remembers how each display is set up, and which screen it uses. |
| [`src/designs.rs`](src/designs.rs) | Keeps the themes, props and screens, in order. |
| [`src/macros.rs`](src/macros.rs) | Keeps the macros, in order, with their symbols, hotkeys and blocks. |
| [`src/timers.rs`](src/timers.rs) | Keeps the quick menu's timers, in order. |
| [`src/keys.rs`](src/keys.rs) | The random keys of macros, props and timers, which slides' actions find them by. |
| [`src/remote_devices.rs`](src/remote_devices.rs) | Keeps the devices paired to control OpenPresenter over the network, with their names and keys. |
| [`src/library/categories.rs`](src/library/categories.rs) | Lists, adds, renames and deletes categories. Deleting one keeps its presentations. |
| [`src/library/decks.rs`](src/library/decks.rs) | Adds, reads, saves, renames, copies and deletes presentations, and decides what happens when a title is already taken. |
| [`src/library/search.rs`](src/library/search.rs) | Searches titles and lyrics, and collects the whole library to export it. |
| [`src/media/pictures.rs`](src/media/pictures.rs) | Stores each picture once, as a file in the media folder's `images` folder with a record of its size and the name of the file it came from, lists them, and tracks which ones are used. |
| [`src/media/purging.rs`](src/media/purging.rs) | Removes pictures, videos and sounds that nothing uses, when purged in Settings → Media. |
| [`src/media/files.rs`](src/media/files.rs) | Keeps a record of each video and sound, and of its poster picture, and lists them. The files themselves are in the media folder's `videos` and `sounds` folders. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| `mod.rs` in other folders | Only lists the files in its folder. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
