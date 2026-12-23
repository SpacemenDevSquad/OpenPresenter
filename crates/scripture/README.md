# Scripture

Bible translations: downloading them from the [Free Use Bible API](https://bible.helloao.org), keeping each in a compact file of its own, and listing the YouVersion Platform translations a key can use (ADR-0022). It looks verses up by a typed reference and searches a downloaded translation's words. It only goes online when asked to, and has no UI.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what it does, and what other crates can use. |
| [`src/bible.rs`](src/bible.rs) | A translation's books, chapters and verses, and the `<id>.bin` file each is kept in. |
| [`src/catalog.rs`](src/catalog.rs) | The list of translations the API offers. |
| [`src/convert.rs`](src/convert.rs) | Turns a downloaded translation into the kept form. |
| [`src/download.rs`](src/download.rs) | Downloads a translation, with its progress, and keeps it. |
| [`src/youversion.rs`](src/youversion.rs) | The YouVersion translations a key can use. |
| [`src/youversion_text.rs`](src/youversion_text.rs) | A YouVersion translation's outline, and its chapters' verses fetched online. |
| [`src/books.rs`](src/books.rs) | The books' English names and abbreviations, with their USFM codes. |
| [`src/reference.rs`](src/reference.rs) | Reads a typed reference such as "John 3:16" and finds its verses. |
| [`src/languages.rs`](src/languages.rs) | Matches translations to the computer's language, to list them first. |
| [`src/search.rs`](src/search.rs) | Finds verses of a downloaded translation by their words. |
| [`src/source.rs`](src/source.rs) | Where translations come from, and how they are fetched. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`; `support.rs` builds a small made-up Bible. The real download runs only with `OPENPRESENTER_NETWORK_TESTS` set, and the real YouVersion listing only with `OPENPRESENTER_YOUVERSION_KEY`. |
| [`tests/fixtures/`](tests/fixtures/) | A made-up translation, list and YouVersion page that the tests read. |
