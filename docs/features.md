# OpenPresenter — Features

This file lists every feature we want OpenPresenter to have, grouped by area. Each feature is tagged with the phase from [`development_plan.md`](development_plan.md) where it is planned.

**Tags**
- `P0`–`P12`: planned for that phase
- `Future`: wanted, not yet scheduled
- ✅ done · 🚧 in progress · ⬜ not started

Keep this file current. Mark features ✅ when they ship, and add new ideas under **Future** rather than slipping them into the current phase.

---

## 1. Presentation output

The core of the app: content on screens, smoothly.

| Status | Feature | Phase |
|---|---|---|
| ✅ | Show a text slide fullscreen on a chosen display | P1 |
| ✅ | Auto-fit text: shrink to fit the slide, with min/max sizes (now the per-box Autosize option, ADR-0010) | P1 |
| ✅ | Next / previous slide from the keyboard | P1 |
| ✅ | Crossfade transition between slides (configurable length, can be set to cut) | P1 |
| 🚧 | Steady 60 fps transitions on low-end hardware (smooth on Apple Silicon; reference hardware is checked before the first public release) | P1 |
| ✅ | Clear text (keep background), clear all, and black screen (until backgrounds arrive in P8, all three show black; buttons and keys removed in P3 at the owner's request, to return as macro commands) | P1 |
| ✅ | Render on demand: near-zero CPU/GPU when nothing is changing | P1 |
| ✅ | Keep the display awake during a show (no screensaver or sleep) | P1 |
| ✅ | Output to **any number** of connected displays at the same time | P2 |
| ✅ | Logical *screens* (e.g. "Audience") assigned to one or more physical displays | P2 |
| ✅ | Hotplug: detect displays connecting/disconnecting and restore assignments | P2 |
| ✅ | Remember display assignments between launches | P2 |
| ✅ | Safe display adding: a 15-second confirmation that reverts, a red ring on the display being chosen, and a ✕ on output windows (ADR-0007) | P3 |
| ✅ | Text styling per text box: font, size or Autosize (fill the box, with optional Min and Max sizes, ADR-0028), color with opacity, weight, italic, underline, strikethrough, all caps, alignment including justify; a background and outline (ADR-0009, ADR-0010, ADR-0013) | P4 |
| ✅ | Bundled OFL fonts (11 families) plus the computer's own fonts; a missing font shows in Noto Sans | P4 |
| ✅ | An aspect ratio (16:9, 16:10, 4:3) and fade time per deck; other screen shapes get black bars (ADR-0013) | P4 |
| ✅ | Settings → Deck: the aspect ratio and fade time new decks start with | P4 |
| ⬜ | Text outline and shadow | P8 |
| ⬜ | Embed system fonts in `.opp` files, so a presentation looks the same on another computer | Future |
| ⬜ | More transitions (slide, wipe, etc.) | Future |
| ✅ | Per-screen looks: each screen (front projector, back/confidence screen, lobby TV) shows its own view. Screens are made in the Overlays tab and chosen per display in Settings → Displays (ADR-0034); a screen can hide the slide, add its own elements, show the current, previous or next slide's text (ADR-0035) and use its own fade time (ADR-0036) | P8 |
| ✅ | Macros: user-programmed actions in the Show sidebar, including clear and black. The Macros tab (⌘4) is built: a zoomable dotted grid where sample blocks snap together as in Scratch (ADR-0064); macros can be added, renamed, duplicated and deleted, and keep their blocks in the library (ADR-0065); blocks can be selected with a box, moved together, copied and deleted (ADR-0066); each macro has a symbol, and pinned macros show in the Show tab's Macros area as a grid or list (ADR-0067); clicking a pinned macro runs it, with blocks to move slides, black out or clear one or every display, wait, and repeat (ADR-0068), put props on screen and take them off, and start or end macros (ADR-0069), move by decks, change a display's screen, and change or hide screens' elements by class (ADR-0070); display, prop and screen variables, "is" / "is not" conditions, and if / if … else blocks (ADR-0071); undo and redo (ADR-0072); hotkeys that run macros, even from other apps (ADR-0074); every command's key can be changed on Settings → Hotkeys (ADR-0075). Audio blocks set Audio Output's, Audio Monitoring's or the live slide's volume (ADR-0081). Timers count down for a length or to a time of day and show on screens through classes (ADR-0082) | P11 |
| ⬜ | Each display fades at its own refresh rate (today all run at the slowest display's rate) | Future |
| ⬜ | Alpha-keyed output for livestream lower thirds | Future |
| ⬜ | NDI output | Future |
| ⬜ | Syphon (macOS) / Spout (Windows) output | Future |

## 2. Media

| Status | Feature | Phase |
|---|---|---|
| ✅ | Images on slides: PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, SVG and (on macOS) HEIC; stored as WebP, animated GIF or SVG without metadata, shrunk to 4K; saved with presentations, decks and the library; unused ones removed (ADR-0023) | P8 |
| ✅ | Animated GIFs play on screen, any number on a slide with videos; copies of one GIF share one player (ADR-0054) | P9 |
| ✅ | Sounds on slides: an Audio element (an icon only the operator sees), converted to AAC, played through Audio Output while its slide is live, with trim, skips, Loop and volume (ADR-0055); kept like pictures, inside playlist files (ADR-0056) | P9 |
| ✅ | Drop pictures, videos and sounds into a slide of the Show grid: they fill it (keeping their shape) or, for sounds, sit at its top-right corner (ADR-0057; the selected slide on Linux) | P9 |
| ⬜ | HEIC pictures on Windows and Linux | Future |
| ⬜ | Gradient backgrounds | Future |
| ✅ | Video playback: videos are H.264 MP4 (others converted automatically by the computer's own encoder), kept in a media folder, played by GStreamer on the output, any number per slide (ADR-0037, ADR-0053) | P9 |
| ✅ | Playlist bundles: File → Export Playlist → OpenPresenter Bundle (.opb) takes a playlist with its pictures and videos to another computer; it opens as a new playlist (ADR-0052) | P9 |
| 🚧 | Hardware video decoding (VideoToolbox / D3D11 / VA-API): GStreamer uses the computer's own decoder where it has one; choosing explicitly and converting frames on the GPU come later | Later |
| ✅ | Looping video backgrounds behind lyrics: Loop in the Playback window, seamless (ADR-0043, ADR-0044) | P9 |
| ✅ | Video as foreground content (announcement videos, countdowns): videos play on slides, with a placeholder where they can't (ADR-0037), loop and brightness (ADR-0041), trim and skip sections in the Playback window (ADR-0042, ADR-0043, ADR-0044), posters in the editor, volume (ADR-0045); playback controls during the show come later | P9 |
| ⬜ | Video transport during the show: play, pause, scrub, end behavior (Loop, trim and skips are in the Playback window) | Later |
| ✅ | Audio from videos to a chosen output device: Settings → Audio → Audio Output, and Audio Monitoring for the Playback window (ADR-0046) | P9 |
| ⬜ | Media bin: browse imported images and videos with thumbnails | Later |
| ✅ | Audio-only playback (walk-in music): a sound on a slide plays while it is live (ADR-0055) | P9 |
| ✅ | Live camera / capture card input, sound input and display capture: a Live Input element on slides, props and screens (ADR-0073, ADR-0076) | P11 |
| ✅ | Cropping pictures, videos and live pictures, by number or by dragging (ADR-0077) | P11 |

## 3. Deck library

| Status | Feature | Phase |
|---|---|---|
| ✅ | One library in the app's local database (SQLite), with all other local data (ADR-0008) | P4 |
| ✅ | Full-text search across titles and lyrics, as you type | P4 |
| ✅ | Categories (one per deck), filtered in the sidebar and managed in Settings | P4 |
| ✅ | Library sidebar on the Show tab that expands and collapses; click to open a deck; right-click to add it to the presentation | P4 |
| ✅ | Open a library deck to view and edit it; rename it; change its category; delete it | P4 |
| ✅ | New empty deck in the library: the Library tab's + makes "Untitled" (one blank slide, the Settings → Deck defaults, in the category being viewed) and opens it (asked for by the owner) | P12 |
| ✅ | Add decks from a presentation to the library (⋯ → Add to Library on each item) | P4 |
| ✅ | Same title asks: Overwrite / Keep both / Skip | P4 |
| ✅ | Clear the library; export and import whole libraries (`.oplib`) | P4 |
| ⬜ | Song metadata: title, authors, copyright, CCLI number | Future |
| ⬜ | Arrangements: the order sections are sung in (labeled sections came in P5) | Future |
| ⬜ | Choose where the library database is stored (so it can sit in a folder that's backed up) | Future |
| ⬜ | Automatic library backups | Future |
| ⬜ | Show CCLI license info on the first or last slide | Future |
| ⬜ | Song usage log for CCLI reporting (local only, exportable) | Future |

## 4. Editing

| Status | Feature | Phase |
|---|---|---|
| ✅ | Snapping while moving and resizing: to the slide's edges and center lines and to other elements' edges and centers, with guide lines; hold ⌘ to turn it off; arrow keys move the selection 2 pixels (ADR-0058) | P10 |
| ⬜ | Create a deck by pasting lyrics; blank lines split them into slides | Future |
| ✅ | Slide editor (Edit tab): add elements (text boxes, rectangles), type on the slide, move, resize, restyle, reorder layers and delete them | P4 |
| ✅ | Rectangles: fill, outline width, solid/dashed/dotted outline, outline color, corner radius | P4 |
| ✅ | Circles (stretch into ovals): fill, outline width, solid/dashed/dotted outline, outline color | P8 |
| ✅ | Select several elements (⌘-click or drag a box) to move them together and change their common settings | P4 |
| ✅ | Color wheel with brightness and opacity, and hex codes (`#RRGGBB` / `#RRGGBBAA`) | P4 |
| ✅ | Editing a library deck saves it to the library | P4 |
| ✅ | ⋯ menu on presentation items: Rename, Add to library, Remove | P4 |
| ✅ | Sidebar tabs: Library, Playlist (decks and dividers in order; click to scroll there; + adds a deck or a divider; right-click to rename or delete; Enter renames in place; drag to reorder), Reflow (ADR-0059) | P4 |
| ✅ | Select several slides in the Show grid (Shift-click, ⌘-click) and copy, paste, duplicate or delete them | P4 |
| ✅ | Dividers: full-width bars with large text and a color, to split a playlist into sections | P4 |
| ⬜ | Label sections and reorder arrangements | Future |
| ✅ | Undo / redo of every change to the playlist or opened deck (⌘Z / ⌘⇧Z, ADR-0011) | P4 |
| ✅ | Copy, paste and duplicate elements and slides (⌘C / ⌘V / ⌘D); add and delete slides | P4 |
| ✅ | Import themes: the user designs how imported text slides look. Themes are made in the Overlays tab (ADR-0025), and `.txt` song imports can use one: its import box receives the lyrics (ADR-0026). Existing slides can be given a theme with Apply Theme… (ADR-0029). PowerPoint imports don't use themes (ADR-0030) | P8 |
| ✅ | Props: ready-made overlays put on and taken off screen quickly, over the live slide (like ProPresenter's props). Made and edited in the Overlays tab (ADR-0024), with their own fade time; put on screen by macros, on one display or all (ADR-0069) | P8 / P11 |
| ✅ | PowerPoint (`.pptx`, `.ppt`) import: each slide becomes a picture, drawn by Microsoft PowerPoint or LibreOffice (chosen in Settings → Deck, ADR-0031), and the file becomes a library deck (ADR-0030) | P8 |
| ⬜ | More shapes (ellipse, line) | Future |
| ✅ | Reorder slides by dragging, in the Show grid and the editor's slide list, within a deck or into another; a selection moves together | P5 |
| ✅ | Triangles, stars and hearts, with a fill and an outline like circles; the + Add Element menu names its groups, Content and Shapes (ADR-0061) | P10 |
| ✅ | The slide's element list in the editor: every element front first, click to select (⌘/Shift-click for several), drag to move in front or behind (ADR-0062) | P10 |
| ✅ | Hide an element with the eye in the element list: drawn on no display or preview, never played, can't be selected or moved (ADR-0063) | P10 |
| ✅ | Rotate elements (all but sounds): a turn handle (Shift steps by 15°, snaps to right angles) and an Angle field; shown turned on screen, videos included (ADR-0060) | P10 |
| ✅ | Deleting slides, elements and skips takes ⌘Delete (Delete on Windows and Linux): a stray Backspace deletes nothing | P10 |
| ✅ | Reflow editor (sidebar tab): every shown slide's text in one place, one field per text box, with deck titles, slide numbers and section labels and colors; edits apply as you type without changing how text looks; Insert Slide Break (⌘Enter) splits a slide, Backspace at its start joins it onto the one before (ADR-0059) | P10 |
| ✅ | Slide labels and colors: label a section of slides (Verse 1, Chorus…) with a color; the label shows on its first slide; kept in library decks; operator window only (ADR-0015) | P5 |
| ✅ | A useful, tidy OS menu bar: Import to Library submenu, Edit (with Cut) in every tab, a Window menu like Finder's (ADR-0014) | P5 |
| ✅ | Tooltips on settings and buttons | P5 |
| ✅ | A redesigned editor toolbar: Layer, Font, Layout, Background and Outline sections; a searchable font dropdown; weights a font lacks are grayed out | P5 |
| 🚧 | The app's name (OpenPresenter) and logo in the menu bar, Dock, window and taskbar: done on macOS, from the app bundle (tried by the owner); on Windows and Linux the window's icon and, on Windows, the icon inside the programs and the setup (ADR-0096), still to be tried there | P12 |
| ⬜ | Web interface for editing and downloading presentations | Future |

## 5. Running a service

| Status | Feature | Phase |
|---|---|---|
| ✅ | Operator window: slide grid with live previews; click a slide to show it | P3 |
| ✅ | Preview vs. live indicator on the current slide | P3 |
| ✅ | Keyboard shortcuts for everything that matters live; each can be changed on Settings → Hotkeys → Commands (ADR-0075) | P3 / P11 |
| ✅ | Playlists / service order: decks and dividers in order (media items come with video) | P5 |
| ✅ | Save and reopen playlists (self-contained, compressed `.opp` presentation files; done early, in P3) | P3 |
| ✅ | Autosaving: the open playlist is saved to its file every few seconds (Settings → Saving; on, every 15 s, by default), unless it has never been saved or its drive isn't connected (ADR-0049) | P9 |
| ✅ | Move through a whole service with the keyboard alone; the Show grid follows the live slide | P5 |
| ⬜ | Messages / announcements overlay | Future |
| ✅ | Countdown timers: made with macro blocks, shown on screens through classes (ADR-0082) | P11 |

## 6. Import

| Status | Feature | Phase |
|---|---|---|
| ✅ | Import ProPresenter 7 `.pro` presentations: text with its layout and styling, groups as colored labels, arrangements, author/copyright/CCLI (ADR-0016, ADR-0017) | P6 |
| ✅ | Import a whole ProPresenter library folder in one go | P6 |
| ✅ | Drop ProPresenter songs, folders and playlists (and `.opp`, `.txt`) on the window to import them | P6 |
| ✅ | Styled parts of a text box (mixed sizes, fonts, colors) and vertical alignment (ADR-0017) | P6 |
| ✅ | Disable slides: never live, skipped by Next/Previous, dimmed; kept from ProPresenter (ADR-0019) | P6 |
| ✅ | Export and import single decks (`.opd`): library right-click → Export…, File → Import to Library, drag & drop (ADR-0020) | P6 |
| ⬜ | Text shadows, outlines around letters and line spacing (ProPresenter imports list them as missing) | Future |
| ✅ | Type on the styled text and style selected characters: font, size, weight, italic, underline, strikethrough, color; ⌘B/⌘I/⌘U (ADR-0018) | P6 |
| ✅ | Song details on decks: author, copyright, CCLI number (Deck tab) | P6 |
| ✅ | Import ProPresenter playlists (`.proplaylist`; headers become dividers) | P6 |
| ✅ | Import song lyrics text, such as SongSelect lyric downloads: title, labeled sections split into slides (lines per slide from the import theme, ADR-0027), CCLI details, optional Title slide (ADR-0022) | P7 |
| ⬜ | Import SongSelect ChordPro files (chords stripped for display, kept in the file) | Future |
| ⬜ | Import SongSelect `.usr` files | Future |
| ⬜ | Drag and drop files into the library to import them | P7 |
| ⬜ | Import from OpenLP / OpenSong / EasyWorship | Future |

> **Note:** CCLI has closed its SongSelect API partner program, so OpenPresenter imports files the user downloads from SongSelect. It does not connect to SongSelect directly.

## 7. Remote control & networking

The architecture is built for this from Phase 3, but the features come later.

| Status | Feature | Phase |
|---|---|---|
| ⬜ | Network remote: next/previous/clear from another device on the local network | Future |
| ⬜ | Stage display (current/next slide, clock) in any browser | Future |
| ⬜ | Bitfocus Companion / Stream Deck support | Future |
| ⬜ | MIDI / OSC control input | Future |
| ⬜ | Mirroring: OpenPresenter on several computers connected over the local network, so someone can edit from another device while the show runs (no cloud) | Future |
| ⬜ | Wireless displays: any device as an output screen, in a web browser or a native app, over the local network | Future |

## 8. Show control & lighting

| Status | Feature | Phase |
|---|---|---|
| ⬜ | Trigger lighting cues from slides (sACN / Art-Net) | Future |
| ⬜ | Send MIDI / OSC messages when a slide goes live | Future |

## 9. Scripture

| Status | Feature | Phase |
|---|---|---|
| ⬜ | Bible verse lookup and display (public-domain translations first) | Future |

## 10. Platform & distribution

| Status | Feature | Phase |
|---|---|---|
| ✅ | Builds for macOS (Apple Silicon + Intel), Windows and Linux in CI | P0 |
| 🚧 | Signed and notarized macOS app; Windows installer; Linux package: built on GitHub from a version tag, or by hand with the scripts in `packaging/` (ADR-0084, ADR-0097) | P12 |
| ✅ | Log files and crash logs written locally (never uploaded): the last 10 launches kept, a notice after a crash; Settings → Logging shows their size, opens and purges the folder, and turns on detailed logs (ADR-0090) | P12 |
| ✅ | OpenPresenter's files (`.opp`, `.opb`, `.oplib`, `.opd`) have their own icons and open in OpenPresenter when double-clicked, on macOS and Windows, and on Linux with an AppImage integration tool; a running OpenPresenter opens them itself (ADR-0095) | P12 |
| ✅ | Updates (opt-in, no tracking): Settings → Updates checks openpresenter.org for a newer version, signed by the developer (ADR-0092); Update Found offers Update Now, Release Notes or Ignore, or updates install themselves when OpenPresenter quits (ADR-0094) | P12 |
| ⬜ | Online documentation that describes every feature, kept up to date automatically from the code and this list; the user guide and first-launch setup guide live there too. Planned in the openpresenter.org repository's `features.md` | Future |

---

## Non-goals

OpenPresenter will **not** have these, even later:

- **Cloud-synced libraries.** Libraries live on the user's disk.
- **Required accounts or sign-in.**
- **Telemetry or analytics.**
- **A web-based or Electron UI for the main app.** The app is native. An optional web *companion* (remote, stage display, editor) is fine.
- **Subscription-gated features.**
