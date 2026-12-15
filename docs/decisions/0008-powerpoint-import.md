# 0008 — PowerPoint import: a picture of each slide

- **Status:** Accepted

## Decision

Each PowerPoint slide becomes a picture that fills a slide of a new deck. It looks exactly right and can't be edited; themes don't apply.

- **Microsoft PowerPoint or LibreOffice does the drawing.** Either one saves a PDF, and `hayro` (pure Rust) draws each page 1920 pixels across (`crates/import-pptx`). PowerPoint is scripted with AppleScript on macOS and COM on Windows; LibreOffice runs hidden with a settings folder of its own.
- **Settings → Deck → Drawn by** picks the app. Only an installed one can be chosen; picking a missing one offers its download page. If the chosen app is gone at import, the other is used. Installed apps are looked up when the page opens, never at startup.
- An **Importing…** window has **Cancel**, checked ten times a second. Cancelling stops the app and imports nothing.
- Everything happens in one temporary folder, deleted whatever the result. Leftovers of a crash go at the next import, once over an hour old.

## Why not

- **PowerPoint's "save as PNG":** does nothing when scripted on macOS.
- **PDFium:** a native library to ship for each system.
- **Our own PowerPoint renderer:** a huge job, and it would look different.

## Watch out

- **PowerPoint on macOS is sandboxed**, and macOS keeps us out of its folder. Files named `~$…` (Office's lock files) are an exception it can read and write anywhere, so the copy is `~$slides.pptx`. If Office ever drops that, imports fail with PowerPoint's message and LibreOffice still works.
- `hayro` switches `flate2` to `zlib-rs` for the whole workspace, so PNGs have different bytes but the same pixels.
