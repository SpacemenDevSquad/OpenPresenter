# 0095 — OpenPresenter's file types: icons, and opening them from the system

- **Status:** Accepted
- **Date:** 2026-11-28
- **Phase:** 12 (added by the owner)

## Context

The owner wants OpenPresenter's own files to have their own icons, and the system to know OpenPresenter opens them, so double-clicking one opens it. The types: playlists (`.opp`), playlist bundles (`.opb`), libraries (`.oplib`) and, the owner agreed, decks (`.opd`). Each system delivers a double-clicked file differently: macOS sends the running (or starting) app an "open these files" message; Windows and Linux start a new copy of the program with the path.

## Decision

- **Icons:** one design for all four and all systems (the owner's choice): a white page with a folded corner, the logo, and a colored band naming the type (OPP violet, OPB indigo, OPLIB blue, OPD purple). `packaging/file-icons/make-file-icons.py` draws them from one template on a Mac and writes `.icns` (macOS), `.ico` (Windows, PNG images 16–256) and PNGs (Linux), which are committed, so the Windows and Linux builds need no drawing tools or fonts.
- **macOS:** `Info.plist` declares the four types (`com.spacemendevsquad.openpresenter.playlist`, `.bundle`, `.library`, `.deck`, with their extensions and MIME types) and OpenPresenter as their owner; playlists and decks as Editor, bundles and libraries as Viewer. winit installs its own application delegate (and panics if it is replaced, though its documentation says otherwise), so the operator adds one method to that delegate's class, `application:openURLs:`, which receives the files at launch and while running. It is objc2 code in `macos.rs` using the Objective-C runtime's `class_addMethod`, with its few `unsafe` calls explained.
- **Windows:** the installer registers each extension to a ProgID (`OpenPresenter.Playlist` and so on) with the type's name, icon and `"openpresenter.exe" "%1"`, for the current user or the computer as installed, and removes them when uninstalled.
- **Linux:** the AppImage carries a shared-mime-info file (by extension, and by each file's first bytes), the icons under `usr/share/icons/hicolor/*/mimetypes`, and `MimeType=` in its desktop entry. An AppImage can't register these itself; tools that integrate AppImages (such as AppImageLauncher) do (the owner's choice).
- **One operator per user:** a copy started with files first tries the operator's own local socket (`ipc::SocketName::for_operator`, per user like the protocol's). If an operator answers, it gets the paths and this copy quits; otherwise this copy listens there. It carries only file paths between copies of the operator, never protocol messages, and never reaches the output engine, so it is not a side channel (CLAUDE.md, Rule 3).
- **Opening them:** whatever the way in, the files wait in `opened_files` until the controller exists, then are handled as if dropped on the window: a playlist or bundle opens (asking about unsaved work), decks and libraries are imported into the library. Dropping an `.oplib` now imports it too. A playlist that started OpenPresenter opens instead of the last playlist. The window comes to the front. The command line takes several files (`openpresenter [FILE...]`).

## Alternatives considered

- **macOS-generated document icons** (`CFBundleTypeIconSystemGenerated`): macOS 13 and later only, and nothing for Windows and Linux.
- **A Settings button that registers the types on Linux:** works without integration tools, but more to build; the owner chose to rely on them.
- **Letting Windows and Linux start a second operator:** two operators fighting over one output engine.

## Consequences

- The icons change only through the script; edit it, run it on a Mac, commit the results.
- A Mac app's file types register when the app is first seen in `/Applications` (or opened). After changing types, `lsregister` or moving the app refreshes them.
- Windows and Linux file opening, and the hand-over between copies there, are compiled but not yet tried on those systems; the hand-over itself is tested.
