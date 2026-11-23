# 0014 — The menu bar and the macOS Window menu

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 5

## Context

At the start of Phase 5 ("Polishing and UX Design") the owner asked for a more useful, tidier menu bar:

- **File:** an **Import to Library** submenu (Text File…, SongSelect…, PowerPoint…). SongSelect and PowerPoint are placeholders for now and are shown greyed out as "coming soon".
- **Edit:** Cut, Copy, Paste, Duplicate and Delete must work in the **Show** tab too, not only the editor, and **Cut** must exist across the app.
- **Window:** a Window menu like Finder's, with full screen in it instead of in View. Finder's Window menu has Minimize, Zoom, Fill, Center, Move & Resize, Full Screen Tile, "Move to" another display, Bring All to Front and Cycle Through Windows.
- The menu bar showing "OpenPresenter" and the logo was **left for Phase 12**: an unbundled program is named after its file, and its Dock icon comes from an app bundle.

Slint builds a native menu bar on macOS (through `muda`), but it doesn't tell macOS which menu is the **Window** menu. Most of Finder's Window items aren't made by Finder at all: macOS adds Fill, Center, Move & Resize, Full Screen Tile, moving to another display and the window list to whichever menu the app registers as its Window menu. AppKit also adds "Enter Full Screen" to any menu titled View, and window-tab items ("Show Tab Bar", "Show All Tabs") when window tabbing is allowed.

## Decision

- **Edit menu:**
  - Its items act on the open tab: the Show tab's selected slides, or the editor's selected elements or slide.
  - **Cut** is copy then delete, everywhere, and ⌘X works in both tabs.
  - The items still have **no keyboard shortcuts** (ADR-0011): a menu shortcut would take ⌘X/⌘C/⌘V away from text fields. The tabs handle those keys themselves.
- **Window menu,** on every OS:
  - Minimize (⌘M);
  - Zoom (maximize or restore);
  - Enter/Exit Full Screen (⌃⌘F on macOS).
- **On macOS,** a small module `apps/operator/src/macos.rs`:
  - after Slint has built the menu bar, finds the menu titled "Window" and calls `NSApplication.setWindowsMenu`. macOS then adds its own window items, like Finder's;
  - before the window is created, turns AppKit's automatic full-screen item off. It registers `NSFullScreenMenuItemEverywhere = NO` for this run only, so nothing is written to the user's preferences. This keeps "Enter Full Screen" out of View and in our Window menu, as the owner asked;
  - before the window is created, turns automatic window tabbing off. OpenPresenter has one window, not document tabs.
- **Dependencies:**
  - The operator gains `objc2`, `objc2-app-kit` and `objc2-foundation`, on macOS only. They are the versions winit 0.30 already uses, so nothing new is downloaded or compiled.
  - Approved by the owner ("register it with macOS").
  - The workspace's `objc2-app-kit` features grow by `NSApplication`, `NSMenu` and `NSMenuItem`.
- **`unsafe`:**
  - The AppKit calls are `unsafe` in objc2. The module allows `unsafe_code` for itself only, and each block has a `// SAFETY:` comment.
  - It checks it runs on the main thread (`MainThreadMarker`).
  - It registers again if Slint rebuilds the menu, for example when the full-screen item's title changes.

## Alternatives considered

| Option | Why not |
|---|---|
| Only our own Window items (no macOS registration) | No Fill, Center, Move & Resize, Tile or moving to another display; the owner chose the macOS behaviour. |
| Shortcuts on the Edit menu items | They would break ⌘C/⌘V/⌘X/⌘Z in text fields (ADR-0011). |
| Set the app name and Dock icon at startup | The owner chose to do it properly with the app bundle in Phase 12. |

## Consequences

- On macOS the Window menu behaves like other Mac apps'. On Windows and Linux it has Minimize, Zoom and Full Screen.
- macOS puts its own window items above ours (Minimize, Zoom), because ours are app actions rather than AppKit's built-in ones.
- A Slint upgrade that registers the Window menu itself would make the module's work unnecessary, but harmless.
