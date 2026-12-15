# Features

What OpenPresenter does now, and what is wanted later. Move a line from **Later** to its section when it ships; new ideas go under **Later**, never into the current phase.

## Showing slides

- Any number of displays at once, fading together, remembered and restored when plugged back in
- Adding a display reverts after 15 seconds unless confirmed, so nobody gets locked out
- Crossfade or cut, per deck; black bars where a display has another shape
- **Screens:** each display can have its own view: hide the slide, add elements, show the current, previous or next slide's text, use another fade time
- The output keeps showing if the operator window crashes
- No sleep or screen saver during a show; near-zero work when idle

## Running a service

- Playlists of decks and colored dividers, saved as `.opp` files
- A grid of live previews: click a slide to show it, or run everything from the keyboard or a clicker
- Disabled slides are skipped
- A preview of each display, and the output's status
- Autosave, recent files, and the last playlist reopened at start
- **Bundles** (`.opb`) take a playlist to another computer with its videos

## Macros

- Build shortcuts by snapping blocks together, as in Scratch; pin them to the Show tab or give them a hotkey that works in any app
- Move by slides or decks, black out or clear, put props on and off, change screens, text and volumes
- Wait, repeat, if and if … else, and countdown timers

## Library

- Every deck in one place, with categories and search as you type over titles and lyrics
- Open, edit, rename, duplicate, or add to the playlist; asks before replacing a deck with the same title
- Export and import one deck (`.opd`) or the whole library (`.oplib`)

## Editing

- Text boxes, rectangles, circles, triangles, stars, hearts, pictures, videos, sounds and live inputs
- Type on the slide as it will look, and style single words: font, size, weight, italic, underline, strikethrough, color
- Text that sizes itself to its box; left, center, right and justified; top, middle and bottom; all caps
- 11 fonts included, and the computer's own
- Fills, outlines and rounded corners; a color wheel with opacity, and hex codes
- Move, resize, rotate and crop, with snapping and guide lines
- An element list to select, reorder or hide elements
- Select several and change them together; undo, redo, copy, paste and duplicate everywhere
- Labels and colors for sections (Verse 1, Chorus…)
- **Reflow:** fix the words on every slide from one list
- **Props** to lay over any slide, and **themes** for imported songs or existing slides
- Song details: author, copyright, CCLI number

## Media

- **Pictures:** PNG, JPEG, WebP, BMP, TIFF, ICO, SVG, animated GIF, and HEIC on macOS; made small, with personal details removed
- **Videos:** any number on a slide, also behind lyrics; converted in the background to play smoothly
- Start, end, skipped parts, loop, brightness and volume for each video
- **Sounds** that play while their slide is live
- A chosen device for the audience, and another for previews
- **Live Input:** cameras, capture cards, sound inputs and the computer's displays
- Drop files straight onto a slide

## Importing

- ProPresenter 7 songs, libraries and playlists, with their layout and styling
- Lyrics text, such as SongSelect downloads, with sections and CCLI details
- PowerPoint files, as a picture of each slide (needs PowerPoint or LibreOffice)
- Drop any of these on the window

> CCLI closed its SongSelect API partner program, so OpenPresenter reads files people download from SongSelect; it doesn't connect to it.

## App

- macOS (Apple Silicon and Intel), Windows and Linux
- Every command's key can be changed
- Signed updates, off until turned on
- Logs and crash files, kept on the computer
- OpenPresenter's files have icons and open when double-clicked
- 🚧 Windows and Linux: app icon, file opening and updates are built, and still need trying

## Later

**Output**
- Text outline and shadow, and line spacing (ProPresenter imports list them as missing)
- More transitions (slide, wipe…)
- Gradient backgrounds
- Each display fading at its own refresh rate
- Alpha-keyed output for livestream lower thirds; NDI; Syphon and Spout
- Messages and announcements over the slide

**Media**
- Play, pause and scrub a video during the show
- A media bin with thumbnails
- Video frames converted on the GPU, and choosing the hardware decoder
- HEIC on Windows and Linux

**Songs and library**
- Arrangements: the order sections are sung in
- Make a deck by pasting lyrics
- SongSelect ChordPro and `.usr` files; OpenLP, OpenSong and EasyWorship
- CCLI details on the first or last slide, and a local song usage log for reporting
- Automatic library backups, and choosing where the library is kept
- System fonts carried inside files
- Bible verses, public-domain translations first

**Editing**
- Lines

**Network** (the protocol is ready for it; local network only)
- A remote for another device
- A stage display in a browser
- Wireless displays: any device as a screen
- Several computers working on the same show
- A web page for editing and downloading presentations
- Stream Deck and Bitfocus Companion; MIDI and OSC control

**Lighting**
- Lighting cues from slides (sACN, Art-Net)
- MIDI and OSC messages when a slide goes live

**Documentation**
- Guides for every feature on openpresenter.org, kept up to date automatically (planned in that repository's `features.md`)

## Never

- Cloud-synced libraries, accounts, telemetry or subscriptions
- A web-based or Electron main app
