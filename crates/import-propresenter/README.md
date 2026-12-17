# ProPresenter import

Turns ProPresenter 7 songs (`.pro`) and playlists (`.proplaylist`) into OpenPresenter presentations: the text, the groups and their colors, the order of the arrangement, and the song's details. Only the operator uses it.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what is imported, and what other crates can use. |
| [`src/song.rs`](src/song.rs) | Reads a song: its slides in the order they are sung, their labels, and the author and copyright. |
| [`src/playlist.rs`](src/playlist.rs) | Reads a playlist and finds its songs, either inside the file or on disk. |
| [`src/colors.rs`](src/colors.rs) | Gives colors to labels that have none, so that neighbors differ. |
| [`src/paths.rs`](src/paths.rs) | Recognizes ProPresenter's files, and reads the file addresses written in them. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| [`src/convert/mod.rs`](src/convert/mod.rs) | Turns a ProPresenter slide into an OpenPresenter slide, and counts what could not be brought over. |
| [`src/convert/element.rs`](src/convert/element.rs) | Turns one thing on a slide into an element, with its place, colors and outline. |
| [`src/convert/effects.rs`](src/convert/effects.rs) | Turns gradients, text shadows, letter outlines and line spacing into ours. |
| [`src/convert/text_style.rs`](src/convert/text_style.rs) | Works out the font, its weight and how the text looks. |
| [`src/convert/size.rs`](src/convert/size.rs) | Works out the size of the slides. |
| [`src/rtf/mod.rs`](src/rtf/mod.rs) | Reads the formatted text (RTF) that ProPresenter stores in each text box. |
| [`src/rtf/document.rs`](src/rtf/document.rs) | What that text holds once it is read: the words, and how each part looks. |
| [`src/rtf/reader.rs`](src/rtf/reader.rs) | Reads the RTF itself, one code or character at a time. |
| [`src/proto/mod.rs`](src/proto/mod.rs) | The parts of ProPresenter's file format that a song uses. |
| [`src/proto/slide.rs`](src/proto/slide.rs) | The parts of the format for slides and what is on them. |
| [`src/proto/text.rs`](src/proto/text.rs) | The parts of the format for text and fonts. |
| [`src/proto/playlist.rs`](src/proto/playlist.rs) | The parts of the format for playlists. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
