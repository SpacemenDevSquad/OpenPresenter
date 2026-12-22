# 0022 — Scripture

- **Status:** Accepted

## Decision

**Bibles are downloaded, not bundled.** Settings → Media → Download Translation… lists what the [Free Use Bible API](https://bible.helloao.org) offers (about 1,500 translations), searched by name, language or abbreviation. Choosing one downloads it in the background.

- The list and each translation come from the internet **only when the user opens the pop-up or chooses one**. Startup does no network.
- A whole translation is one file, `/api/{id}/complete.simple.json`. The BSB is 8 MB and downloads in about a second.
- Downloads run **one at a time**, on a thread of their own. Another one chosen meanwhile waits its turn. The top bar shows them in **a bar of their own**, beside the videos' one (0011). A bar not shown leaves no gap.

**Each translation is one file** in the media folder's `scripture` folder, named by its id: `BSB.bin`, `eng_kjv.bin`. Ids are unique and safe in file names; full names aren't. The app shows the name kept inside the file. Each file holds:

- `OPBIBLE\0`, then the format version (a little-endian `u32`, 1), then the translation's details and then its books, both `postcard`.
- The details come first so the list of translations reads only the start of each file.
- The BSB is 3.9 MB, read whole in 4 ms (release build, M1 Pro). Headings, footnotes and line breaks are left out: only the verses are kept.
- It is written to `<id>.bin.partial` and then renamed, so a cut-short download never looks finished.
- Files stay until **Purge Scripture…**, which asks, then deletes them all. Moving the library takes them along. Backups leave them out: they can be downloaded again.

**YouVersion Platform translations are internet only.** The pop-up has two buttons at the top: **Free Bible API** and **YouVersion**. A line under them says which is downloaded and which is internet only.

- Each church uses **its own key**, typed in Settings → Media. **Get a Key…** opens YouVersion's apps page. The developer agreement says a key must be kept "confidential and not share[d] with any third-party", so none ever goes in this public repository. The key is kept in the library's settings as plain text, so backups have it.
- The YouVersion tab lists every translation the key can use (`GET /v1/bibles`, all languages, 99 a page). With no key, or one YouVersion refuses (401 or 403), the middle of the pop-up says so.
- Choosing one **adds** it: its number, names, abbreviation and language are kept in the library's settings, never its text. The caching guide says "Don't download Bibles in bulk, and don't store Bible text permanently", so verses will be fetched a passage at a time while online, kept only as long as each response's `Cache-Control` allows.

## Why not

- **Bundled Bibles:** megabytes most churches would never use.
- **A folder per translation:** it would only ever hold the one file.
- **The JSON as downloaded:** twice the size, and slower to read.
- **A SQLite file per translation:** heavier to write. Search will build its own index when it comes.
- **Downloading YouVersion translations:** about 1,189 chapter requests each, which their terms forbid and their rate limits would stop.
- **Shipping one key for everyone:** the agreement says keys stay confidential, and every church would share one rate limit.

## Watch out

- Licenses vary: about half the translations don't allow commercial use. Each keeps its website and license link.
- The catalog's checksums don't match the simple file, so they can't be checked. The download is HTTPS only, and its id must match the one asked for.
- An id becomes a file name, so only 1–64 letters, digits, `_` or `-` are accepted.
