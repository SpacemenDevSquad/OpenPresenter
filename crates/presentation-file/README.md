# Presentation files

Reads and writes OpenPresenter's own files: playlists (`.opp`), single presentations (`.opd`), libraries (`.oplib`) and bundles (`.opb`). Each is one file with its pictures and sounds inside, compressed to be easy to send.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: how the files are laid out, and what other crates can use. |
| [`src/presentations.rs`](src/presentations.rs) | Reads and writes `.opp` files. |
| [`src/decks.rs`](src/decks.rs) | Reads and writes `.opd` files: one presentation from the library. |
| [`src/macros.rs`](src/macros.rs) | Reads and writes `.opm` files: one macro. |
| [`src/libraries.rs`](src/libraries.rs) | Reads and writes `.oplib` and `.opb` files. |
| [`src/packed.rs`](src/packed.rs) | What travels beside a file's data (pictures, sounds and fonts). Writes libraries and bundles with their videos and sounds inside, and reads them back without holding those in memory. |
| [`src/plain_text.rs`](src/plain_text.rs) | Makes a presentation from plain text. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| [`src/container/format.rs`](src/container/format.rs) | The version and the numbers that the file format is made of. |
| [`src/container/writing.rs`](src/container/writing.rs) | Writes the sections of a file. The old file is only replaced once the new one is complete. |
| [`src/container/reading.rs`](src/container/reading.rs) | Reads the sections of a file, and refuses damaged files and newer versions. |
| [`src/container/compression.rs`](src/container/compression.rs) | Compresses and decompresses with Brotli. |
| `mod.rs` in other folders | Only lists the files in its folder. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
| [`tests/fixtures/`](tests/fixtures/) | Small made-up files that the tests read. |
