# 0016 — ProPresenter 7 import

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 6

## Context

Most churches moving to OpenPresenter come from ProPresenter 7. The owner asked for:
- importing a ProPresenter **library** into the OpenPresenter library;
- importing a ProPresenter **playlist** (planned as out of scope before; the owner added it);
- dragging those files onto the window, and having OpenPresenter work out what to do with them.

No sample files were available at the start of the phase, so this phase builds the groundwork and tests it with files made in code. Real files will be tested when the owner provides them.

The owner chose:
- **Library import:** two menu items under File → Import to Library: **ProPresenter Library Folder…** (every `.pro` file in a folder and its subfolders) and **ProPresenter Songs…** (chosen `.pro` files). Our file dialog library (`rfd`) can't offer folders and files in one dialog on every OS. Both ask for a category, like a text import, with Overwrite / Keep both / Skip for titles that already exist.
- **Playlist import:** File → **Import Playlist** → **ProPresenter Playlist…** *replaces* the open playlist, like Open: it offers to save unsaved changes first. The result is a new, unsaved playlist named after the ProPresenter one. Its decks are **not** added to the library.
- **Song details** (author, copyright, CCLI number) are **kept**.
- **Slide order** follows the song's **arrangement**: the one the playlist entry chose, else the one chosen in ProPresenter, else the first. Without one, each group appears once, in order.
- **New dependencies:** `prost` and `zip` (approved).
- **Dropping files** through Slint's winit hook is approved as an exception to "only `apps/output` uses winit".

## Decision

### What is imported

| ProPresenter | OpenPresenter |
|---|---|
| Song (`rv.data.Presentation` in a `.pro` file) | A deck at the Settings → Deck default size and fade |
| A slide's text boxes (RTF) | One text box filling the slide, with the boxes' text one after another. Fonts, colors and positions are not imported. |
| Group (Verse 1, Chorus) and its color | A slide label (ADR-0015), opaque |
| Arrangement | The slide order. A repeated group repeats its slides. |
| CCLI author (or artist credits), year and publisher, song number | `DeckInfo`: author, copyright ("1779 Public Domain"), CCLI number |
| Playlist header | A divider with its color |
| Playlist song entry | The song as a deck, in the arrangement the entry chose |
| A single slide placed in a playlist | A one-slide deck |
| Placeholder or Planning Center entry | The item linked to it, if any |

**Reported, never dropped silently:**
- pictures, video and audio on slides (a slide with only media becomes blank, to keep the order);
- songs a playlist refers to but doesn't contain;
- empty placeholders;
- entries that aren't songs or headers;
- files that aren't ProPresenter files.

They are listed in one message after the import.

### Reading the files

- ProPresenter 7 files are **protocol buffers**.
- The new `crates/import-propresenter` reads them with **`prost`**. The few messages we need are written out **by hand**, with the names and field numbers of the community's reverse-engineered `.proto` files (<https://github.com/greyshirtguy/ProPresenter7-Proto>, MIT; credited in `proto.rs`).
- A protocol buffer reader skips fields it doesn't know, so these partial messages read whole files. This needs no `protoc`, no build script and no generated code: about 30 small structs instead of thousands of generated lines.
- **RTF:** a small reader of our own keeps words, paragraphs and line breaks. This includes macOS's `\` line breaks, `\'hh` (Windows-1252) and `\uN` characters. It skips font, color and style tables. No dependency is needed.
- **Playlists:** a `.proplaylist` (ProPresenter's File → Export) is a **zip** archive. It holds the playlist (`data`) and copies of its songs, which are matched by file name. A playlist file from ProPresenter's own folders isn't zipped; its songs are read from the paths it gives, on this computer. The `zip` crate reads both cases, with only its pure-Rust inflate (no compressors, no C code).
- Songs of a library import are read on a **background thread**, so a large library doesn't freeze the window.

### Song details on decks

- `Item` and `LibraryDeck` gain `info: DeckInfo { author, copyright, ccli_number }`.
- This means `.opp`/`.oplib` **format 4**, **protocol version 4** and **database schema 6** (three new columns; existing decks get empty details).
- Format-3 files aren't converted before 1.0 (owner's rule).
- The editor's Deck tab shows and edits them under **Song Details**. They are never shown on the projector yet; CCLI reporting and lyric footers can use them later.

### Dropping files on the window

- Slint has no event for files dropped from outside the app.
- The operator turns on Slint's `unstable-winit-030` feature and reads winit's `DroppedFile` with `WinitWindowAccessor::on_winit_window_event`.
- The operator still doesn't depend on winit itself, and Slint stays the only UI.
- Each kind of file is handled as its menu item would handle it:
  - `.pro` files and folders go to the library, all in one import;
  - `.txt` files go to the library too;
  - a `.proplaylist` or `.opp` opens in place of the playlist (one at a time).
- winit reports each file of a drop separately, so files are **collected for 150 ms** and handled together.
- A drop that arrives while a dialog is open waits until the controller is free. It is never handled inside another action.

## Alternatives considered

| Option | Why not |
|---|---|
| Generate code from all the `.proto` files (`prost-build` + `protoc`) | Needs `protoc` on every build machine (or committed generated code). That is thousands of lines and many types for the dozen we read, at a cost to compile time. |
| `protox` (pure-Rust `.proto` compiler) in a build script | No `protoc` needed, but it is another build dependency and still generates every type. |
| An RTF crate | We only need the text and line breaks; a reader of about 200 lines avoids another dependency. |
| One dialog for folders and files | `rfd` can't do it on every OS. Two menu items work the same everywhere. |
| Ask what to do with each dropped file | Slower, and each kind of file has one obvious action. |
| Handling drops with a native (per-OS) API | Three implementations of what winit already does, through Slint, on all three OSes. |

## Consequences

- **Real files still need testing.** When the owner provides sample `.pro` and `.proplaylist` files, they become fixtures with snapshot tests (Phase 6 "Done when"). Mismatches between the community `.proto` files and real files will show up there.
- `unstable-winit-030` may change in a minor Slint release. If it does, only `apps/operator/src/drops.rs` needs updating.
- Dropping files doesn't work on **Wayland** (winit 0.30 doesn't report drops there). The File menu still imports.
- `CLAUDE.md`'s winit rule now names this exception.
