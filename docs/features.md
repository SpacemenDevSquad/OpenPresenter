# OpenPresenter — Features

Every feature OpenPresenter has, and every one we want, grouped by area.

✅ done · 🚧 in progress · ⬜ not started

Keep this file current: add new ideas as ⬜, and mark them ✅ when they ship.

---

## 1. Presentation output

The core of the app: content on screens, smoothly.

| Status | Feature |
|---|---|
| ✅ | Show a text slide fullscreen on a chosen display |
| ✅ | Auto-fit text: shrink to fit the slide, with min/max sizes (now the per-box Autosize option, ADR-0005) |
| ✅ | Next / previous slide from the keyboard |
| ✅ | Transitions between slides: None (a cut, the default) or Fade, with a time; a quick click ends the running one at once; an edit of the live slide cuts (ADR-0002, ADR-0005) |
| 🚧 | Steady 60 fps transitions on low-end hardware (smooth on Apple Silicon; reference hardware is checked before the first public release) |
| ✅ | Clear text (keep background), clear all, and black screen, as macro blocks |
| ✅ | Render on demand: near-zero CPU/GPU when nothing is changing |
| ✅ | Keep the display awake during a show (no screensaver or sleep) |
| ✅ | Output to **any number** of connected displays at the same time |
| ✅ | Logical *screens* (e.g. "Audience") assigned to one or more physical displays |
| ✅ | Hotplug: detect displays connecting/disconnecting and restore assignments |
| ✅ | Remember display assignments between launches |
| ✅ | Safe display adding: a 15-second confirmation that reverts, a red ring on the display being chosen, and a ✕ on output windows (ADR-0003) |
| ✅ | Text styling per text box: font, size or Autosize (fill the box, with optional Min and Max sizes, ADR-0005), color with opacity, weight, italic, underline, strikethrough, raised or lowered small text, all caps, alignment including justify; a background and outline (ADR-0005) |
| ✅ | Bundled OFL fonts (11 families) plus the computer's own fonts; a missing font shows in Noto Sans |
| ✅ | An aspect ratio (16:9, 16:10, 4:3, or custom ones added in Settings → Deck by ratio, resolution or display) and transition per deck; other screen shapes get black bars (ADR-0005) |
| ✅ | Settings → Deck: the aspect ratio and transition new decks start with |
| ✅ | Fonts travel inside `.opp`, `.opd`, `.oplib` and `.opb` files, so a presentation looks the same on another computer; a computer without them keeps them in a Fonts folder (Settings → Media: open, purge unused) (ADR-0002) |
| ✅ | More transitions: Card, Wipe, Block and Push, each Left, Right, Up or Down, and Confetti; a slide can override its deck's transition (ADR-0005) |
| ✅ | Per-screen looks: each screen (front projector, back/confidence screen, lobby TV) shows its own view. Screens are made in the Overlays tab and chosen per display in Settings → Displays (ADR-0010); a screen can hide the slide's content by type or by class, add its own elements, and override the slides' transitions with its own |
| ✅ | Any text box (on a slide, prop or screen) can show the current, previous or next slide's text, the live song's CCLI details (author, copyright, CCLI song number and the church's license number from Settings → Deck), a timer (with an overtime color), or the current time in any time zone (the zones searched by name), from Config, which every element's sections end with (ADR-0010) |
| ✅ | Macros: user-programmed actions in the Show sidebar, including clear and black. The Macros tab (⌘4) is built: a zoomable dotted grid where sample blocks snap together as in Scratch (ADR-0014); macros can be added, renamed, duplicated and deleted, and keep their blocks in the library; blocks can be selected with a box, moved together, copied and deleted; each macro has a symbol, and pinned macros show in the Show tab's Macros area as a grid or list; clicking a pinned macro, or Run (▶) on the Macros tab, runs it (its "When this macro runs" blocks shine green as it starts; the macro list resizes, and arrows hide it and the palette), with blocks to move slides, black out or clear one or every display, wait, and repeat, put props on screen and take them off, and start or end macros, move by decks, change a display's screen, and change or hide elements by class (on slides, props and screens); display, prop and screen variables, "is" / "is not" conditions, and if / if … else blocks; undo and redo; hotkeys that run macros, even from other apps (ADR-0015); every command's key can be changed on Settings → Hotkeys. Audio blocks set Audio Output's, Audio Monitoring's or the live slide's volume. Timer blocks start, stop, reset and add time to the Show tab's timers, start stacks when one ends, and show one through classes. Each macro has its own variables (text, number, display, prop, screen or timer): "set" blocks name and set them, round copies go into any place of their kind or "is", and "When (variable) changes" stacks run when one changes |
| ✅ | Export macros as `.opm` files and import them on another computer (File → Import Macro…, dropping or double-clicking); prop, screen, timer and macro choices are cleared on import (ADR-0014) |
| ✅ | Each display fades at its own refresh rate (ADR-0002) |
| ⬜ | NDI® output |
| ⬜ | Sound on NDI® displays: the same sound as the computer's output |
| ⬜ | Syphon (macOS) / Spout (Windows) output |
| ⬜ | An OBS plugin that shows OpenPresenter's output in OBS, as if it were a display |
| ✅ | Split one display into several outputs, up to 4 × 4, for a video splitter |

## 2. Media

| Status | Feature |
|---|---|
| ✅ | Images on slides: PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, SVG and HEIC; stored as WebP, animated GIF or SVG without metadata, shrunk to 4K; saved with presentations, decks and the library; kept in an Images folder until purged in Settings → Media, which keeps those the library or the open playlist uses (ADR-0009) |
| ✅ | Animated GIFs play on screen, any number on a slide with videos; copies of one GIF share one player (ADR-0009) |
| ✅ | Sounds on slides: an Audio element (an icon only the operator sees), converted to AAC, played through Audio Output while its slide is live, with trim, skips, Loop and volume (ADR-0012); carried inside playlist files, and kept in a Sounds folder until purged in Settings → Media |
| ✅ | Drop pictures, videos and sounds into a slide of the Show grid: they fill it (keeping their shape) or, for sounds, sit at its top-right corner (ADR-0006; the selected slide on Linux) |
| ✅ | Gradient backgrounds: the color pop-out turns a shape's or a text box's background into a gradient, with a second color and an angle (ADR-0005) |
| ✅ | Video playback: videos are H.264 MP4 (others converted automatically by the computer's own encoder), kept in the media folder's Videos folder, played by GStreamer on the output, any number per slide (ADR-0011) |
| ✅ | Playlist bundles: File → Export Playlist → OpenPresenter Bundle (.opb) takes a playlist with its pictures and videos to another computer; it opens as a new playlist (ADR-0004) |
| ✅ | Hardware video decoding (VideoToolbox / D3D11 / VA-API): GStreamer uses the computer's own decoder where it has one, and frames go to the GPU as YUV, converted to RGB there (ADR-0011) |
| ✅ | Looping video backgrounds behind lyrics: Loop in the Playback window, seamless (ADR-0011) |
| ✅ | Video as foreground content (announcement videos, countdowns): videos play on slides, with a placeholder where they can't (ADR-0011), loop and brightness, trim and skip sections in the Playback window, posters in the editor, volume |
| ✅ | Video and sound transport during the show: when the live slide has one video or sound, a play/pause button and a bar with times under the output preview on Show; dragging it is live on the output (ADR-0011) |
| ✅ | Audio from videos to a chosen output device: Settings → Audio → Audio Output, and Audio Monitoring for the Playback window (ADR-0012) |
| ✅ | Media bin: + Add Element → Image, Video or Audio browses what is stored, pictures and videos as tiles with their names, with a search box |
| ✅ | Audio-only playback (walk-in music): a sound on a slide plays while it is live (ADR-0012) |
| ✅ | Live camera / capture card input, sound input and display capture: a Live Input element on slides, props and screens (ADR-0013) |
| ⬜ | Multiple audio outputs and multiple audio input channels: send OpenPresenter's sound to several outputs at once, and choose channels of a many-channel sound input |
| ✅ | Cropping pictures, videos and live pictures, by number or by dragging (ADR-0006) |

## 3. Deck library

| Status | Feature |
|---|---|
| ✅ | One library in the app's local database (SQLite), with all other local data (ADR-0004) |
| ✅ | Full-text search across titles and lyrics, as you type |
| ✅ | Categories (one per deck), filtered in the sidebar and managed in Settings |
| ✅ | Library sidebar on the Show tab that expands and collapses; click to open a deck; right-click to add it to the presentation |
| ✅ | Open a library deck to view and edit it; rename it; change its category; delete it |
| ✅ | New deck in the library: the Library tab's + asks for Import… (the same five as File → Import to Library), Paste Lyrics… or Blank. Blank makes "Untitled" (one blank slide, the Settings → Deck defaults, in the category being viewed) and opens it |
| ✅ | Add decks from a presentation to the library (⋯ → Add to Library on each item) |
| ✅ | Same title asks: Overwrite / Keep both / Skip |
| ✅ | Clear the library; export and import whole libraries (`.oplib`) |
| ✅ | Song details: title, author, copyright, CCLI number (Edit → Slides) |
| ✅ | Choose the folder the library is stored in (Settings → Library): it moves there and OpenPresenter reopens; Reset to Default moves it back. A missing folder is asked about at startup |
| ✅ | Automatic library backups (Settings → Library), off until turned on: at launch, every 30 minutes, every hour, every day or when quitting; in the settings folder or a chosen one; the last 10 or another number are kept; Back Up Now; Restore Backup… |
| ✅ | Show CCLI license info on the first or last slide, or any other: a text box set to Song info (ADR-0010) |

## 4. Editing

| Status | Feature |
|---|---|
| ✅ | Snapping while moving and resizing: to the slide's edges and center lines and to other elements' edges and centers, with guide lines; hold ⌘ to turn it off; arrow keys move the selection 2 pixels (ADR-0006) |
| ✅ | Create a deck by pasting lyrics (Library tab + → Paste Lyrics…); blank lines split them into slides, and section names become labels |
| ✅ | Slide editor (Edit tab): add elements (text boxes, rectangles), type on the slide, move, resize, restyle, reorder layers and delete them |
| ✅ | Rectangles: fill, outline width, solid/dashed/dotted outline, outline color, corner radius |
| ✅ | Circles (stretch into ovals): fill, outline width, solid/dashed/dotted outline, outline color |
| ✅ | Select several elements (⌘-click or drag a box) to move them together and change their common settings |
| ✅ | Color wheel with brightness and opacity, and hex codes (`#RRGGBB` / `#RRGGBBAA`) |
| ✅ | Editing a library deck saves it to the library |
| ✅ | ⋯ menu on presentation items: Rename, Add to library, Remove |
| ✅ | Sidebar tabs: Library, Playlist (decks and dividers in order; click to scroll there; + adds a deck or a divider; right-click to rename or delete; Enter renames in place; drag to reorder), Reflow (ADR-0006) |
| ✅ | Select several slides in the Show grid (Shift-click, ⌘-click) and copy, paste, duplicate or delete them |
| ✅ | Dividers: full-width bars with large text and a color, to split a playlist into sections; the color is picked in a small pop-out and changes at once |
| ✅ | Undo / redo of every change to the playlist or opened deck (⌘Z / ⌘⇧Z, ADR-0006) |
| ✅ | Copy, paste and duplicate elements and slides (⌘C / ⌘V / ⌘D); add and delete slides |
| ✅ | Import themes: the user designs how imported text slides look. Themes are made in the Overlays tab (ADR-0010), and `.txt` song imports can use one: its import box receives the lyrics. Existing slides can be given a theme with Apply Theme… PowerPoint imports don't use themes (ADR-0008) |
| ✅ | Props: ready-made overlays put on and taken off screen quickly, over the live slide (like ProPresenter's props). Made and edited in the Overlays tab (ADR-0010), with their own transition (None, Fade, Card, Wipe, Push or Confetti, on and off); put on every display with a click in the quick menu on Show, or by macros on one display or all (ADR-0014) |
| ✅ | PowerPoint (`.pptx`, `.ppt`) import: each slide becomes a picture, drawn by Microsoft PowerPoint or LibreOffice (chosen in Settings → Deck), and the file becomes a library deck (ADR-0008) |
| ✅ | Lines: width, color, solid, dashed or dotted, and arrowheads; a click on the line adds a point to drag, which curves it; points are selected (several with ⌘/Ctrl), moved and deleted (ADR-0005, ADR-0006) |
| ✅ | Reorder slides by dragging, in the Show grid and the editor's slide list, within a deck or into another; a selection moves together |
| ✅ | + Add Element → Image, Video or Audio: choose one already stored (pictures and videos as tiles with their names, three in a row; sounds by name), with a search box, or Import from Files… Pictures keep the name of the file they came from |
| ✅ | Triangles, stars and hearts, with a fill and an outline like circles; the + Add Element pop-out shows each element with its symbol, under Content and Shapes (ADR-0005) |
| ✅ | The slide's element list in the editor: every element front first, click to select (⌘/Shift-click for several), drag to move in front or behind (ADR-0006) |
| ✅ | Hide an element with the eye in the element list: drawn on no display or preview, never played, can't be selected or moved (ADR-0005) |
| ✅ | Rotate elements (all but sounds): a turn handle (Shift steps by 15°, snaps to right angles) and an Angle field; shown turned on screen, videos included (ADR-0005) |
| ✅ | Deleting slides, elements and skips takes ⌘Delete (Delete on Windows and Linux): a stray Backspace deletes nothing |
| ✅ | Reflow editor (sidebar tab): every shown slide's text in one place, one field per text box, with dividers, deck titles, slide numbers (from 1 in each deck) and section labels and colors; edits apply as you type without changing how text looks; Insert Slide Break (⌘Enter) splits a slide, Delete Slide Break (or Backspace at its start) joins it onto the one before (ADR-0006); a line above each slide has its number and a ⋯ menu, the same as a right-click on the slide; a slider sets the size of its text |
| ✅ | Slide labels and colors: label a section of slides (Verse 1, Chorus…) with a color; the label shows on its first slide; Set Label lists the last 10 used, then New Label…; kept in library decks; operator window only (ADR-0005) |
| ✅ | A useful, tidy OS menu bar: Import to Library submenu, Edit (with Cut) in every tab, a Window menu like Finder's (ADR-0015) |
| ✅ | Tooltips on settings and buttons |
| ✅ | A redesigned editor toolbar: Layer, Font, Layout, Background and Outline sections; a searchable font dropdown; weights a font lacks are grayed out |
| 🚧 | The app's name (OpenPresenter) and logo in the menu bar, Dock, window and taskbar: done on macOS, from the app bundle (tried by the owner); on Windows and Linux the window's icon and, on Windows, the icon inside the programs and the setup (ADR-0017), still to be tried there |
| ⬜ | Web interface for editing and downloading presentations |

## 5. Running a service

| Status | Feature |
|---|---|
| ✅ | Operator window: slide grid with live previews; click a slide to show it |
| ✅ | Preview vs. live indicator on the current slide |
| ✅ | Keyboard shortcuts for everything that matters live; each can be changed on Settings → Hotkeys → Commands (ADR-0015) |
| ⬜ | A switch to turn global hotkeys (the ones that work from other apps) on and off |
| ✅ | Playlists / service order: decks and dividers in order (media items come with video) |
| ✅ | Save and reopen playlists (self-contained, compressed `.opp` presentation files; done early, in P3) |
| ✅ | Autosaving: the open playlist is saved to its file every few seconds (Settings → Saving; on, every 15 s, by default), unless it has never been saved or its drive isn't connected (ADR-0004) |
| ✅ | Move through a whole service with the keyboard alone; the Show grid follows the live slide |
| ✅ | Live pop-out windows that show what each screen is showing, to preview screens on the computer's own display: the share button on the Show sidebar's preview (ADR-0003) |
| ✅ | Countdown timers: the Show tab's, used by macro blocks and shown through classes (ADR-0014) |

## 6. Import

| Status | Feature |
|---|---|
| ✅ | Import ProPresenter 7 `.pro` presentations: text with its layout and styling, groups as colored labels, arrangements, author/copyright/CCLI (ADR-0007) |
| ✅ | Import a whole ProPresenter library folder in one go |
| ✅ | Drop ProPresenter songs, folders and playlists (and `.opp`, `.txt`) on the window to import them |
| ✅ | Styled parts of a text box (mixed sizes, fonts, colors) and vertical alignment (ADR-0005) |
| ✅ | Disable slides: never live, skipped by Next/Previous, dimmed; kept from ProPresenter (ADR-0005) |
| ✅ | Export and import single decks (`.opd`): library right-click → Export…, File → Import to Library, drag & drop (ADR-0004) |
| ✅ | Text shadows (color or gradient, blur, distance, angle), outlines around letters and line spacing, per text box (ADR-0005); ProPresenter imports bring them in (ADR-0007) |
| ✅ | Type on the styled text and style selected characters: font, size, weight, italic, underline, strikethrough, raised or lowered, color; ⌘B/⌘I/⌘U (ADR-0006) |
| ✅ | Import ProPresenter playlists (`.proplaylist`; headers become dividers) |
| ✅ | Import song lyrics text, such as SongSelect lyric downloads: title, labeled sections split into slides (lines per slide from the import theme, ADR-0010), CCLI details, optional Title slide (ADR-0007) |
| ⬜ | Import from OpenLP |
| ⬜ | Import from OpenSong |
| ⬜ | Import from EasyWorship |

> **Note:** CCLI has closed its SongSelect API partner program, so OpenPresenter imports files the user downloads from SongSelect. It does not connect to SongSelect directly.

## 7. Remote control & networking

The network server and the remote's side of OpenPresenter are built; the remote's pages come next (ADR-0023).

| Status | Feature |
|---|---|
| ✅ | Network remote: next and previous, and the quick menu's pinned macros, props and timers, from another device on the local network. Settings → Connections → Networking listens on a port (8543 unless changed); Remote Controller lets devices pair as a Controller over an encrypted connection (a code to compare on both screens, and a password if required) and lists them, named by themselves, to remove. The Web Remote pairs, signs in again and names itself, then shows Previous and Next (grayed out when there is nowhere to go) and Macros, Props and Timers tabs, kept up to date, in OpenPresenter's UI theme |
| ✅ | The live slide on the Web Remote, drawn on the device by OpenPresenter's own renderer (WebAssembly) from the playlist sent ahead and kept there (500 MB a playlist, 900 MB in all), so the service sends only which slide is live. A Slides view shows every slide small, with its dividers, to tap one to go to it. Previous and Next say where they are going until OpenPresenter confirms, through a dropped connection too |
| ⬜ | Wireless displays: any device on the local network as an output screen or a stage display (current and next slide, clock), in a web browser (the Web Remote, with the same renderer) or a native app |
| ✅ | Web Remote: Settings → Connections → Networking downloads it from GitHub (progress in the downloads bar), checks for updates (also at launch if asked, pre-releases if asked), shows its version and size, deletes it, and hosts it only when Host Web Remote is on, with a QR code of its address beside the section for phones to scan. The address after "Listening at" can be selected and copied. Networking works without it |
| ⬜ | Bitfocus Companion / Stream Deck support |
| ⬜ | MIDI / OSC control input |
| ✅ | Mirroring (ADR-0024): another OpenPresenter edits the master's playlist live over the local network (no cloud): Settings → Connections → Mirroring (switch, new mirrors, password, paired mirrors, your name and color); Connection → Mirror OpenPresenter Instance… pairs with a code over the encrypted channel; every edit reaches the others within a moment, element by element, pictures, sounds and fonts included; clicks and Next, Previous, Clear and Black on a mirror go live on the master; undo takes back only your own edits; Save saves on the master; the mirror's own playlist comes back after; a mirror has no Library, Overlays or Macros tab, and New, Open and Save As are off; its quick menu is the master's (pinned macros, props, timers; no making timers); the others' faces in the top bar and on the slides they have open, in the color of whoever there edited last; a selected element, or a Reflow box being typed in, is locked to everyone else; toasts on the master when a mirror connects or leaves; a mirror's top bar shows the master's address; no mirroring in circles; videos (records and posters for everyone, the file pulled to the master when a mirror adds one); a switch takes live control away from mirrors; a mirror's Live Inputs choose from the master's devices, with the master's preview at 5 pictures a second |
| ⬜ | Finding mirroring masters on the network without typing the address (mDNS) |
| ⬜ | Screen sharing from a computer: another Mac, Windows or Linux computer shares its screen with OpenPresenter, to show it on the displays |
| ⬜ | Screen sharing from a phone or tablet: the same, from iPhone, iPad and Android |

## 8. Show control & lighting

| Status | Feature |
|---|---|
| ⬜ | Trigger lighting cues from slides (sACN / Art-Net) |
| ⬜ | Send MIDI / OSC messages when a slide goes live |
| ✅ | Slide actions: a slide runs macros, shows or hides props, and starts, stops or resets timers when it goes live (Edit → Slides → Slide Actions; ADR-0005), marked with the macros symbol in the slide lists. They run only when a different slide goes live, and find each by a random key, so in another library they do nothing |

## 9. Scripture

| Status | Feature |
|---|---|
| ✅ | Download Bible translations from the Free Use Bible API: Settings → Media → Download Translation…, searched, your language first, one at a time in the background with a bar in the top bar (ADR-0022) |
| ✅ | Settings → Media opens or purges the folder translations are kept in |
| ✅ | Look up verses by reference (John, John 3, John 3:16, 3:16, 3) and search a downloaded translation's words (ADR-0022) |
| ✅ | Import Bible verses to the library: Library + → Bible Verses… or File → Import to Library; a downloaded or YouVersion translation, a click or Shift-click run of verses, then a theme and a category. They fill slides like lyrics, with raised verse numbers; the deck's copyright is the translation, and for YouVersion its copyright line too (ADR-0022) |
| ✅ | YouVersion translations in the Bible Verses dialog, under their own heading after those downloaded, your language first, looked up by reference and fetched online a chapter at a time with the church's key; hidden without a valid key (ADR-0022) |
| ✅ | Settings → Media → YouVersion API key, with Get a Key… opening YouVersion's page for one (ADR-0022) |

## 10. Platform & distribution

| Status | Feature |
|---|---|
| ✅ | Builds for macOS (Apple Silicon + Intel), Windows and Linux in CI |
| 🚧 | Signed and notarized macOS app; Windows installer; Linux package: built on GitHub from a version tag, or by hand with the scripts in `packaging/` (ADR-0017); the first GitHub release, 0.12.0-alpha.1, has all four installers; still to be tried on every system |
| ✅ | Messages and open and save dialogs of its own (`crates/dialogs`): the logo on information, a yellow triangle with the logo on warnings and errors; AppKit on macOS (10.15 and up), a window in the UI theme on Windows, the desktop portal and a dialog in the window on Linux |
| ⬜ | Signed Windows installer and programs: an Authenticode code-signing certificate (such as Azure Trusted Signing), so Windows SmartScreen doesn't warn about an unknown publisher. Windows has no notarization; signing is its equivalent |
| ✅ | Log files and crash logs written locally (never uploaded): the last 10 launches kept, a notice after a crash; Settings → Maintenance → Developer shows their size, opens and purges the folder, and turns on detailed logs (ADR-0016) |
| ✅ | OpenPresenter's files (`.opp`, `.opb`, `.oplib`, `.opd`) have their own icons and open in OpenPresenter when double-clicked, on macOS and Windows, and on Linux with an AppImage integration tool; a running OpenPresenter opens them itself (ADR-0019); Windows and Linux still to be tried |
| ✅ | Updates (opt-in, no tracking): Settings → Maintenance → Updates checks openpresenter.org for a newer version, signed by the developer (ADR-0018); Update Found offers Update Now (with a progress bar, and Cancel while downloading), Release Notes or Ignore, or updates install themselves when OpenPresenter quits; pre-releases only with Include pre-releases on; installing on Windows and Linux still to be tried |
| ✅ | Uninstall: Settings → Maintenance → Uninstall OpenPresenter… removes it on every system, keeping or removing its library, settings and logs (ADR-0017). On Windows also from Settings → Apps, through the installer's uninstaller; uninstalling on Windows and Linux still to be tried |
| ✅ | Choose the video decoder explicitly (VideoToolbox / D3D11 / VA-API, or software) instead of GStreamer picking one: Settings → Media → Video decoder (ADR-0011) |
| ⬜ | Online documentation that describes every feature, kept up to date automatically from the code and this list; the user guide and first-launch setup guide live there too. Planned in the openpresenter.org repository's `features.md` |
| ⬜ | iPad version. Slint, wgpu and GStreamer run on iPadOS. Needed first: one program instead of two (iPad apps can't start others), output on the external display through UIKit scenes, a license the App Store accepts (or shipping outside it), a touch-friendly operator window, and replacements for the menu bar, file drops, double-click opening, the library folder choice and sound device choice. Not possible there: display capture, PowerPoint import, built-in updates, global hotkeys, and more than one external display |

## 11. Design and website

| Status | Feature |
|---|---|
| ✅ | Redesign the operator window: more professional, still sleek and modern (ADR-0020). Built: the top bar, glass-like panels, the playlist's heading, boxed switches, font and colors on every screen. Left: polishing from the owner's notes |
| ✅ | A slider for how many slides go in a row on Show, 2 to 5; they fill the row (ADR-0020) |
| ✅ | UI themes for the operator window: Violet, Dark (grays, no haze) and Orange (ADR-0020) |
| ✅ | Props beside Macros in the Show sidebar, as a grid with pictures or a list (Settings → User Interface) |
| ✅ | Timers beside them, always a list: + adds one (a name, "For a length" or "Until a time of day", and Keep counting past zero); Start / Stop and Reset on each; right-click to edit or delete. Kept in the library, reset at each start |
| ✅ | Macros use the quick menu's timers, and show them through classes (ADR-0014) |
| ✅ | Settings → Timers: the timers in a box that scrolls, to make, change and delete them |
| ✅ | A search bar on the Settings page that finds a setting by name and jumps to it |
| ✅ | Show the quick menu's timers on screens, or any slide or prop, without a macro: a text box's Config → Content → Timer (ADR-0010) |
| ✅ | Redesign openpresenter.org to describe the features and help sell the app |

---

## Non-goals

OpenPresenter will **not** have these, even later:

- **Cloud-synced libraries.** Libraries live on the user's disk.
- **Required accounts or sign-in.**
- **Telemetry or analytics.**
- **A web-based or Electron UI for the main app.** The app is native. An optional web *companion* (remote, stage display, editor) is fine.
- **Subscription-gated features.**
