# 0007 — Importing songs: ProPresenter 7 and lyrics text

- **Status:** Accepted

## Decision

**ProPresenter** (`crates/import-propresenter`): songs and library folders go to the library; a playlist opens in place of the current one.

- The files are protocol buffers, read with `prost`. The few messages we need are written by hand from the community's `.proto` files (MIT, credited in `proto.rs`); unknown fields are skipped, so no `protoc` or generated code is needed. A small reader of our own handles the RTF text.
- **It should look as it did in ProPresenter:** positions, fonts, sizes, colors, mixed styles, text shadows, letter outlines, line spacing, backgrounds with their gradients, outlines, arrangement order, disabled slides and song details come over. The deck takes the nearest of our three shapes.
- **Every label gets a color.** ProPresenter keeps some group colors outside its exports, so a group without one takes the color of a same-named group in the import, else violet, blue, red and green in turn, never matching its neighbor.
- **Nothing is dropped silently.** Media, rotated boxes, shadows of boxes, simplified gradients (only the first and last color are kept, and round ones become straight) and missing songs are listed after the import.

**Lyrics text** (`crates/import-text`), such as a SongSelect download or lyrics pasted after + on the Library tab: the title, the sections (as labels) and the CCLI footer are recognized, and slides are split evenly to the number of lines the chosen theme holds (2 with no theme). Sections keep the file's order. Text with no headers or footer becomes one slide per block. Pasted lyrics take the title that was typed, else their own, else their first line.

## Why not

- **Generating code from every `.proto`:** thousands of lines and a build tool, for about 30 small structs.
- **A separate SongSelect import:** CCLI closed its API partner program, and its download is a plain text file.
- **Repeating the chorus after each verse:** the owner chose the file's order.

## Watch out

- ProPresenter's angles go counterclockwise; ours go clockwise. A letter outline's width is taken as a percentage of the font size, half of it inside the letter, as macOS text does it. The songs tested so far have no letter outlines or gradients, and their shadows are turned off, so these are only tested with made-up songs.
- The owner's real songs are copyrighted and never committed. Run them with `OPENPRESENTER_PROPRESENTER_SAMPLES` or `OPENPRESENTER_TEXT_SAMPLES` set to their folder.
- A slide leaves out "is enabled" when it is disabled. A song where no slide has the flag comes from software that doesn't write it, and is imported enabled.
