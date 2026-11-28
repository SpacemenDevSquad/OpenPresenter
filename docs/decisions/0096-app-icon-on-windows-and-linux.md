# 0096 — The app's icon on Windows and Linux

- **Status:** Accepted
- **Date:** 2026-11-28
- **Phase:** 12

## Context

On macOS the app bundle gives OpenPresenter its name and logo in the menu bar and Dock (the owner checked it). Windows takes a program's icon from inside the `.exe`, and both Windows and Linux show a window's own icon while it runs; neither was set, so they would show a generic icon.

## Decision

- **The window's icon:** the operator's main window and Playback window set Slint's `icon` to the logo (`packaging/file-icons/app-256.png`), for the title bar and taskbar on Windows and the window on Linux.
- **The icon inside the programs:** on Windows, both programs' build scripts put `packaging/file-icons/app.ico` into the program with **winresource** (MIT; approved by the owner), a build-time-only dependency with no runtime part, used only when building for Windows. The setup program uses the same icon.
- Both files are drawn from `docs/assets/logo.svg` by `packaging/file-icons/make-file-icons.py` and committed, like the file icons (ADR-0095).

## Alternatives considered

- **embed-resource:** similar; winresource is the more widely used of the two for icons.
- **Writing the `.rc` resource file by hand and calling the resource compiler:** what winresource already does, with fewer mistakes.

## Consequences

- A Windows build needs Windows' resource compiler, which comes with the Visual Studio Build Tools the build already needs.
- winresource is a build tool, so it isn't in Settings → Credits (ADR-0083).
- On Linux under Wayland, the taskbar icon comes from the desktop entry the AppImage integration installs, not the window's.
