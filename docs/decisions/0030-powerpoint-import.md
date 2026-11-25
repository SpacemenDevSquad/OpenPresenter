# 0030 — PowerPoint import: one picture per slide, drawn by PowerPoint or LibreOffice

- **Status:** Accepted (Settings → Deck can now choose PowerPoint or LibreOffice: ADR-0031; on macOS PowerPoint now works in OpenPresenter's own temporary folder, and imports can be cancelled: ADR-0032)
- **Date:** 2026-11-24
- **Phase:** 8 (part 4)

## Context

The owner's design for PowerPoint import:
- **No themes:** each slide is **converted into a picture**, and the pictures become a deck.
- **The contents can't be edited** in OpenPresenter. The slides look as they did in PowerPoint.
- The user needs **Microsoft PowerPoint or LibreOffice** installed. Without either, an **error with two buttons** leads to their download pages.

No Rust library draws PowerPoint slides well, so an installed app has to. On the owner's Mac (PowerPoint 16), scripting PowerPoint's **"save as PNG" does nothing**, even with the right folder, a wait and other path forms. **"Save as PDF" works.** LibreOffice's command-line PDF export is also its most dependable route, on every OS.

## Decision

- **Both apps save a PDF, and OpenPresenter draws each page.**
  - New crate `crates/import-pptx`. `Converter::find` picks PowerPoint if it is installed, else LibreOffice.
  - **PowerPoint on macOS:** scripted with AppleScript (`osascript`). PowerPoint is sandboxed: it can only read and write its own folder (`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp`), so the file is copied there and the PDF saved there. It quits PowerPoint afterwards if it wasn't already open. macOS asks once for permission to control PowerPoint.
  - **PowerPoint on Windows:** its COM interface from PowerShell, hidden and read-only (`SaveAs` with `ppSaveAsPDF`).
  - **LibreOffice:** `soffice --headless --convert-to pdf`, with its own settings folder so it works while LibreOffice is open. It is looked for in its usual install places and on the `PATH`.
  - Everything is done in a temporary folder that is always removed.
- **Drawing the pages:** `hayro` 0.9 (new dependency, Apache-2.0 OR MIT, pure Rust), chosen by the owner over PDFium, which would have meant shipping a native library for each OS. Each page is drawn **1920 pixels across** (its height follows the slide's shape), on white.
- **The deck:** each picture is stored as WebP like any other picture (`media::import_rgba`, ADR-0023), and fills its slide (`ImageBox::filling`).
  - The deck's aspect ratio is whichever of 16:9, 16:10 or 4:3 is closest to the slides' shape.
  - It is titled after the file and gets the default fade.
  - The import asks for a category like other imports. **File → Import to Library → PowerPoint…** (no longer "coming soon") and dropping `.pptx`/`.ppt` files both import.
  - The conversion runs off the UI thread.
- **No app installed:** a dialog explains that PowerPoint or LibreOffice is needed, with **Get PowerPoint** and **Get LibreOffice** buttons that open the download pages in the browser. Pages open only when clicked; OpenPresenter makes no network calls itself.
- **Side effect:** `hayro` turns on `flate2`'s `zlib-rs` backend (pure Rust) for the whole workspace. PNGs are therefore written with different bytes but the same pixels (checked), so the `slide-render` snapshot files were re-encoded.

## Alternatives considered

- **PowerPoint's "save as PNG":** it doesn't work when scripted on macOS (see Context).
- **PDFium (`pdfium-render`):** the most exact PDF drawing, but a native library would have to be shipped for each OS.
- **Our own PowerPoint renderer:** far too large a job, and it would look different from PowerPoint for a long time.
- **Using import themes for PowerPoint text:** the owner chose pictures.

## Consequences

- PowerPoint import needs PowerPoint (macOS, Windows) or LibreOffice (any OS).
- Tested on macOS with PowerPoint and the owner's own file: 13 slides in about 5 seconds. The Windows PowerPoint and LibreOffice paths compile and lint for every OS but weren't run on this machine.
- The slides are pictures: their text can't be edited or searched. The deck can still be reordered, labeled and so on like any deck.
- Import themes are for text imports only.
- Unlike the other `import-*` crates, `import-pptx` outputs plain pixels rather than model types. Storing pictures is the `media` crate's job, so the operator turns the pixels into stored pictures and a deck. This keeps `import-pptx` from depending on `media`.
