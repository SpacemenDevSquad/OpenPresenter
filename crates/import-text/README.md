# Text import

Turns a plain text file of lyrics into a presentation. It understands section headers such as Verse 1 and Chorus, as in a CCLI SongSelect download. Any other text becomes one slide for each block of lines. Only the operator uses it.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: its options, reading a file, and putting the presentation together. |
| [`src/headers.rs`](src/headers.rs) | Tells whether a line is a section header, and what the section is called. |
| [`src/sections.rs`](src/sections.rs) | Splits the text into blocks, and long sections into even slides. |
| [`src/songselect_footer.rs`](src/songselect_footer.rs) | Reads the authors, copyright and CCLI number under a SongSelect download. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
| [`tests/fixtures/`](tests/fixtures/) | Small made-up files that the tests read. |
