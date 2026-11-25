# 0032 — PowerPoint's sandbox on macOS, and an Importing window with Cancel

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 8 (part 4)
- **Builds on:** ADR-0030, ADR-0031

## Context

The owner tried dropping `.pptx` files into the app:
- **With PowerPoint it failed:** "couldn't read or write ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/…: Operation not permitted".
  - ADR-0030 copied the file into PowerPoint's own folder, because PowerPoint is sandboxed.
  - macOS protects other apps' folders. The terminal used for testing already had that permission, but the OpenPresenter app doesn't.
- **With LibreOffice it worked but took a while.** The owner asked for a small window with a spinner saying **"Importing…"**, so the app doesn't look frozen, and a **Cancel** button to back out of a mistake.

## Decision

- **No more PowerPoint folder.** PowerPoint's sandbox has an exception that lets it read and write files whose name starts with `~$` anywhere: Office uses those names for its lock files.
  - So the file is copied into OpenPresenter's **own temporary folder** as `~$slides.pptx`, and PowerPoint saves `~$slides.pdf` next to it.
  - Neither app touches the other's protected folder.
  - Tested on the owner's Mac with the owner's file.
  - If a later PowerPoint drops that exception, the import fails with PowerPoint's error message, and LibreOffice can be chosen instead (ADR-0031).
- **The Importing window** opens while PowerPoint files are converted: a spinning arc, "Importing…", what is being imported, and **Cancel**. The spinner animates only while the window is open.
  - The window blocks the Show tab's keys, like other dialogs.
  - A second PowerPoint import while one is running is refused with a message.
- **Cancel** sets a flag that the import thread checks:
  - `import-pptx` now starts PowerPoint's script or LibreOffice itself and checks the flag ten times a second. When it is set, the program is **stopped**.
  - The flag is also checked between pages and slides.
  - **Nothing is imported:** no deck, no pictures stored. The window closes at once.
  - When PowerPoint is the app, stopping its script can leave the presentation open in PowerPoint. LibreOffice runs hidden and is stopped completely.

- **No files left behind:** each conversion works in one temporary folder, holding the copied file, the PDF and LibreOffice's settings. It is deleted as soon as the PDF has been read, after success, an error or Cancel alike. A folder left by an import that never finished (OpenPresenter crashed or was force-quit) is removed by the next import once it is over an hour old. Younger ones may belong to an import still running.

## Alternatives considered

- **Office's shared folder** (`~/Library/Group Containers/UBF8T346G9.Office`): also protected on recent macOS.
- **Asking the user to grant OpenPresenter access to other apps' data:** an extra permission prompt, for something the `~$` names avoid.
- **A progress bar:** the apps don't report progress while converting, so it couldn't show anything true.

## Consequences

- PowerPoint imports work from the app itself, not only from a terminal.
- A long import can be cancelled.
