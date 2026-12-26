# 0022 — Scripture

- **Status:** Accepted

## Decision

**Bibles are downloaded, not bundled.** Settings → Media → Download Translation… lists what the [Free Use Bible API](https://bible.helloao.org) offers (about 1,500 translations), searched by name, language or abbreviation. Those in the computer's language come first, then the rest by name; the system's two-letter language code is matched to the API's three-letter ones with a small ISO 639 table rather than a library. Choosing one downloads it in the background.

- The list and each translation come from the internet **only when the user opens the pop-up or chooses one**. Startup does no network.
- A whole translation is one file, `/api/{id}/complete.simple.json`. The BSB is 8 MB and downloads in about a second.
- Downloads run **one at a time**, on a thread of their own. Another one chosen meanwhile waits its turn. The top bar shows them in **the downloads bar**, beside the videos' one (0011); the Web Remote's download (0023) shares it, and hovering lists both. A bar not shown leaves no gap.

**Each translation is one file** in the media folder's `scripture` folder, named by its id: `BSB.bin`, `eng_kjv.bin`. Ids are unique and safe in file names; full names aren't. The app shows the name kept inside the file. Each file holds:

- `OPBIBLE\0`, then the format version (a little-endian `u32`, 1), then the translation's details and then its books, both `postcard`.
- The details come first so the list of translations reads only the start of each file.
- The BSB is 3.9 MB, read whole in 4 ms (release build, M1 Pro). Headings, footnotes and line breaks are left out: only the verses are kept.
- It is written to `<id>.bin.partial` and then renamed, so a cut-short download never looks finished.
- Files stay until **Purge Scripture…**, which asks, then deletes them all. Moving the library takes them along. Backups leave them out: they can be downloaded again.

**Finding verses.** A typed reference is read as book, chapter and verses: "John", "John 3", "John 3:16", "John 3:16-18", and "3:16" or "3" within the book shown. Books are found by the translation's own names, then English names and abbreviations through their USFM codes; the start of a name picks the first book it fits ("Jo" is Joshua). A range stays in one chapter, as YouVersion's passages do. Anything else is searched as words, in downloaded translations only:

- Each verse is kept once more in a plain form (lowercase, no punctuation) when the translation is opened: 19 ms for the BSB. A search scans that text: 2.6 ms (release build, M1 Pro).
- Verses with the words together come first, then those with every word anywhere.

**Importing verses.** Library + → Bible Verses… and File → Import to Library → Bible Verses… open a dialog: the translations downloaded, then under a YouVersion heading those YouVersion's key allows (the last one used chosen), a search for a reference or words, and the verses found. A click chooses a verse, Shift-click a run; a click on a verse found by words shows its chapter. Import… asks for a theme and a category, as a text file does (0010).

- Verses run together and fill each slide up to the theme's line count (two without a theme), like lyrics. Each verse number is raised text (0005); a new chapter's first verse shows its chapter ("4:1"). A verse that doesn't fit starts the next slide; one too long for a slide alone is split between words.
- Lines are counted as they will be drawn, on the drawing thread, which owns the fonts: 10 ms for 60 slides (release build, M1 Pro).
- The deck is called by its reference and translation, "John 3:16–18 (BSB)". The translation's name is its copyright, so a Song info box shows it (0005).

**YouVersion Platform translations are internet only**: never downloaded, only searched and fetched online. The Download pop-up offers only the Free Bible API, and Settings → Media labels its button so.

- Each church uses **its own key**, typed in Settings → Media, where it shows as typed. **Get a Key…** opens YouVersion's apps page. The developer agreement says a key must be kept "confidential and not share[d] with any third-party", so none ever goes in this public repository. The key is kept in the library's settings as plain text, so backups have it.
- The caching guide says "Don't download Bibles in bulk, and don't store Bible text permanently", so verses are fetched a chapter at a time when they are listed, and kept only while the dialog is open. The list of translations (360 for a key, 4 pages, about 1 s) is kept for the hour its `Cache-Control` allows; an outline (books, chapters and verse numbers, no text: 1.6 MB, 0.7–0.9 s) for the session.
- The dialog shows the YouVersion section only when the list loaded: nothing for no key or a refused one, and "Can't reach YouVersion" when offline. The computer's language comes first, then the rest by name.
- A chosen translation's outline is a `Bible` with empty verses, so references are read and looked up exactly as for a downloaded one; each fetched chapter fills its verses in. Words can't be searched, since that would need the whole text. YouVersion serves one chapter per request (a whole book or a range across chapters is refused), so "John" alone lists chapter 1.
- Verses are split from the passage's HTML at its `<span class="yv-v" v="16">` marks, leaving out the number labels, notes and headings. Every translation checked (20 languages) uses only `div` and `span` and the same marks, so a few lines read it rather than an HTML library.
- The imported deck's copyright is the translation's name and YouVersion's copyright line for it.

## Why not

- **Bundled Bibles:** megabytes most churches would never use.
- **A folder per translation:** it would only ever hold the one file.
- **The JSON as downloaded:** twice the size, and slower to read.
- **A SQLite file per translation:** heavier to write.
- **A full-text index (SQLite FTS, tantivy):** a new dependency, and a scan of 4 MB of plain text is already fast enough.
- **Downloading YouVersion translations:** about 1,189 chapter requests each, which their terms forbid and their rate limits would stop.
- **Shipping one key for everyone:** the agreement says keys stay confidential, and every church would share one rate limit.

## Watch out

- Licenses vary: about half the translations don't allow commercial use. Each keeps its website and license link.
- The catalog's checksums don't match the simple file, so they can't be checked. The download is HTTPS only, and its id must match the one asked for.
- An id becomes a file name, so only 1–64 letters, digits, `_` or `-` are accepted.
