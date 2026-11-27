<div align="center">

<img src="docs/assets/logo.svg" width="112" alt="OpenPresenter logo">

# OpenPresenter

**A fast, free, open-source presentation app for churches.**

[![CI](https://github.com/SpacemenDevSquad/OpenPresenter/actions/workflows/ci.yml/badge.svg)](https://github.com/SpacemenDevSquad/OpenPresenter/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)
![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)

</div>

---

OpenPresenter puts song lyrics, scripture, images and video on projectors and screens during worship services. It is built to replace ProPresenter: it launches fast, stays responsive, and runs well on old hardware.

> **Status: pre-alpha.** The operator window runs a show on any number of displays from OpenPresenter's own presentation files, with a searchable library of decks and a slide editor, imports from ProPresenter, song lyrics and PowerPoint, pictures on slides, props and import themes, a different look for each display, videos, animated GIFs and sounds on slides (any number at once), autosaving, playlist bundles with their videos, snapping, rotation and an element list in the editor, a Reflow tab to fix every slide's text in one place, macros built from blocks (with timers, and hotkeys that work from other apps), live cameras, sound inputs and display capture, cropping, and changeable keys for every command (Phases 1–11). See [`development_plan.md`](docs/development_plan.md) for where the project is and what comes next.

---

## Why OpenPresenter exists

Most churches use ProPresenter. It is powerful, but:

- **It is slow.** It takes a long time to launch and still lags once it is open.
- **It moved to cloud saving.** Every change syncs to the cloud, which makes startup worse and ties your library to someone else's servers.
- **It is expensive** and gets more complicated with every release.

The open-source alternatives are much less developed. OpenPresenter aims to do the core job well: get words onto a screen smoothly and reliably, on whatever computer the church already owns.

## Principles

1. **Speed over everything.** The app should launch in under a second and never stutter on screen. It has to run well on a ten-year-old laptop with integrated graphics.
2. **Your library is yours.** Decks live in a database on your own computer, and you can export the whole library to a file at any time. There is no cloud sync, no account and no telemetry.
3. **Reliability during a service.** The projector output runs in its own process. If the editor crashes, the slide on screen stays up.
4. **Simple to operate.** A volunteer who has never used it should be able to run a service.
5. **Built one step at a time.** Small, finished, tested milestones. No half-built features.

## Platforms

| Platform | Minimum version | Notes |
|---|---|---|
| macOS | 11 Big Sur | Intel and Apple Silicon (universal binary) |
| Windows | 10 | x86_64 |
| Linux | Recent distros | X11 and Wayland. On Wayland, outputs use fullscreen-on-display requests. |

## What it will do

The full list is in [`features.md`](docs/features.md). In short:

- Show lyric slides on any number of displays, with smooth transitions
- Play video and show image backgrounds behind text
- Keep a searchable deck library on disk
- Build a service order (playlist) for each week
- Import from **ProPresenter 7** files and **CCLI SongSelect** lyrics downloads (or any lyrics text)
- Later: a network remote, stage display, NDI output and lighting triggers

## How it's built

OpenPresenter is written in **Rust** and runs natively, with no web views or Electron.

| Layer | Technology |
|---|---|
| Operator UI | [Slint](https://slint.dev) |
| Output windows | [winit](https://github.com/rust-windowing/winit) + [wgpu](https://wgpu.rs) (Metal / DX12 / Vulkan / GL) |
| Text layout | [cosmic-text](https://github.com/pop-os/cosmic-text) |
| Slide drawing | [tiny-skia](https://github.com/linebender/tiny-skia) |
| Video | [GStreamer](https://gstreamer.freedesktop.org) via `gstreamer-rs`, with hardware decoding |
| Library | Plain files + SQLite index (`rusqlite`) |
| Hotkeys | [`global-hotkey`](https://github.com/tauri-apps/global-hotkey) |
| ProPresenter import | `prost` + community reverse-engineered `.proto` definitions |

### Architecture

```
┌─────────────────┐   Commands / Events    ┌──────────────────────┐
│  Operator app   │ ─────────────────────▶ │   Output engine      │
│  (Slint UI)     │ ◀───────────────────── │   (winit + wgpu)     │
└─────────────────┘   local socket         │  one window per      │
        ▲                                  │  display             │
        │  same protocol (future)          └──────────────────────┘
┌─────────────────┐
│ Network remote  │
└─────────────────┘
```

- **Two processes.** The *operator app* is where you build and run the show. The *output engine* draws to the projectors. They talk through one small, versioned protocol (`crates/protocol`).
- **Draw once, show many times.** Each slide is drawn into an image a single time, cached and uploaded to the GPU. Changing slides or crossfading costs almost nothing, even on weak hardware.
- **Render on demand.** When nothing on screen is changing, the app uses close to zero CPU and GPU.

### Repository layout

```
crates/
  protocol/             Command & Event types shared by every process
  model/                Songs, slides, arrangements, themes (pure data)
  slide-render/         Slide → image
  ipc/                  The local socket between the two apps
  presentation-file/    .opp presentation files and .oplib library files
  database/             The local SQLite database: library, displays, settings
  import-propresenter/  ProPresenter 7 importer       (Phase 6)
  import-text/          Text and SongSelect lyrics     (Phase 7)
  import-pptx/          PowerPoint, as slide pictures  (Phase 8)
  media/                Converting pictures, videos and sounds  (Phases 8–9)
apps/
  output/               Output engine  → binary: openpresenter-output
  operator/             Operator UI    → binary: openpresenter
docs/
  decisions/            Architecture Decision Records (ADRs)
  assets/               Logo and images
.github/                CI workflow, issue & PR templates
```

## Building

1. Install Rust with [rustup](https://rustup.rs). The right toolchain is picked automatically from `rust-toolchain.toml`.
2. On **Linux**, also install the fontconfig development files, which the operator window needs (for example `sudo apt install libfontconfig1-dev`).
3. Install **GStreamer** (video and audio, ADR-0037):
   - **macOS:** `brew install gstreamer` (about 1 GB, because Homebrew adds every plugin and 110 libraries; none of that ships with the app), or the official universal installers (runtime and devel) from [gstreamer.freedesktop.org](https://gstreamer.freedesktop.org/download/).
   - **Windows:** the official MSVC 64-bit installers (runtime and devel), a `pkg-config` (for example `choco install pkgconfiglite`), `PKG_CONFIG_PATH` set to GStreamer's `lib\pkgconfig`, and its `bin` folder on `PATH`.
   - **Linux:** `sudo apt install libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-plugins-good` (or your distribution's equivalents).
4. Build everything and start the app:

```sh
cargo build --release
./target/release/openpresenter          # the operator window (Windows: target\release\openpresenter.exe)
```

Build the whole workspace, not just the operator: the operator starts the output engine (`openpresenter-output`) from the same folder.

### Using it

- **Choose where to show.** Open **Settings → Connections → Displays** (⌘5 / Ctrl+5) and click **Add display…**. Point at a display in the list to see it ringed in red, choose it and click OK, then click **Keep** within 15 seconds. If you don't (for example because the output now covers your screen), the display is removed again by itself. **Nothing is shown until you add a display.** Added displays are remembered, and ones that are unplugged and plugged back in get the output back within a second. Each added display has a screen dropdown (**Default**, or one of the screens made in the Overlays tab) and **Rename**, which gives it a name of your own, shown in the live preview, macros and display capture.
- **Failsafe.** Move the mouse over an output window and a **✕** appears in its top-right corner for a few seconds; click it to stop showing on that display.
- **Build your library.** **File → Import to Library → Text File…** turns text files into library decks. Song lyrics with section headers, such as a CCLI SongSelect lyrics download, get a Title slide, labeled and colored sections split into slides (the import theme sets the lines per slide, two without one; **Settings → Deck** sets the Title slide), and the song's authors, copyright and CCLI number; other text gets one slide per block of lines (try `docs/samples/amazing-grace.txt`). You choose a category; if a deck with the same title exists, you choose Overwrite, Keep both or Skip. **File → Import to Library → PowerPoint…** (or dropping `.pptx` files) turns each PowerPoint slide into a picture and the file into a library deck; it needs Microsoft PowerPoint or LibreOffice installed to draw the slides (**Settings → Deck → Drawn by** chooses which, among the installed ones; an **Importing…** window shows while it works, with **Cancel**; the slides can't be edited afterwards). **File → Import to Library → ProPresenter Library Folder…** imports every ProPresenter 7 song (`.pro`) in a folder, and **ProPresenter Songs…** chosen ones: each slide keeps its layout and styling (fonts, sizes, colors, ALL CAPS, backgrounds), groups become colored slide labels, and the arrangement order and author/copyright/CCLI number come over. Media, shadows and line spacing don't yet; anything left out is listed. **⋯ → Add to Library…** next to an item in a presentation adds it to the library too. Right-click a library deck → **Export…** saves it as a `.opd` file to share; **File → Import to Library → OpenPresenter Deck…** (or dropping `.opd` files on the window) brings decks in. **Settings → Library** manages categories and can export, import or clear the whole library (`.oplib` files, with the videos its decks use).
- **Find and add decks.** The library sidebar on the left of the **Show** tab (⌘L to show or hide it) searches titles and lyrics as you type and filters by category (**All** also lists decks with no category). Click a deck to open it (it shows in place of the presentation, with a bar to go back); right-click to add it to the presentation, rename it, change its category or delete it.
- **Edit slides** in the **Edit** tab (⌘2). It edits the open presentation, or a library deck you opened (click it in the library); changes to a library deck are saved to the library straight away. Pick a slide on the left. On the slide: click an element to select it, ⌘-click (Ctrl-click) or drag a box around elements to select several, drag to move (several move together; edges and centers snap to the slide's edges and center and to other elements, with violet guides; hold ⌘ to move freely; the arrow keys move the selection 2 pixels at a time), drag the handles to resize one (hold **Shift** to keep its shape), drag the round handle above it to turn it (hold **Shift** for 15° steps; it snaps to right angles when close; or type an **Angle** under Rotation), drop pictures from your computer onto the Edit tab to add them (or drop pictures, videos and sounds straight onto a slide in the **Show** tab: pictures and videos fill it, keeping their shape, and a sound's icon goes to its top-right corner), double-click a text box to type on it as it will look (Esc or a click outside stops typing); select characters (drag, Shift-click, double-click a word, triple-click a line) and the toolbar's font, size, weight, I/U/S and color change only them (⌘B/⌘I/⌘U too; ⌘A selects all the text), while with nothing selected they change the whole box (fields say "Multiple" where its text mixes styles; the size applies on Enter); **⌘A** selects every element on the slide; **⌘Delete** (the **Delete** key on Windows and Linux) removes the selection, so a stray Backspace deletes nothing. The toolbar on the right has two tabs. **Deck** sets the deck's aspect ratio (16:9, 16:10, 4:3) and fade time (how long the fade into each of its slides takes; 0 is a cut), and its song details (author, copyright, CCLI number). **Slide** has the slide's **element list** (every element, front first: click one to select it, even when it is hidden behind others, ⌘/Shift-click for several, drag a row to move it in front of or behind the others, and click its **eye** to hide it from every display and from playing), then **+ Add Element** (content: text box, image, video, audio or **live input**, which takes in a camera or capture card, a sound input or one of the computer's displays, chosen with **CONFIG → Input**: a picture shows live on the outputs (with Brightness, and **Show Pointer** for a display), a sound plays through Audio Output (with Volume; the editor shows a small microphone icon), the editor shows a placeholder with the source's name, and a source that isn't plugged in shows nothing; the sidebar shows a small preview of the chosen camera or display, or a wave that moves with the sound; shapes: rectangle, circle, triangle, star or heart. Pictures are converted to small WebP files, or kept as SVG or animated GIF, without their metadata; videos go on the slide at once and are converted in the background to H.264 MP4 with the computer's own encoder (a progress bar beside the output's status shows how far, with details on hover; **Settings → Video** can turn this off, or set a smaller maximum resolution than 4K for older computers), kept once in OpenPresenter's media folder, and play on the output (from a temporary copy until converted, and until its slide leaves the screen; a message shows if the computer can't play one; videos are never deleted on their own: **Settings → Video** shows the video folder's size, opens it and purges it), with their sound on the device chosen in **Settings → Audio → Audio Output** (the Playback window uses **Audio Monitoring**; each has a **Volume** slider, 100% by default, to make it quieter), and show their picture from 1 second in, in the editor, or a placeholder when the file is missing), **Crop** for pictures, videos and live pictures (Top, Bottom, Left and Right in percent, or click **Crop** or double-click one and drag its dark handles, or drag the box to move the crop over the picture; the part cut off shows faintly, the box shrinks with the crop and the picture stays put; Esc or **Done** to finish), a picture's or shape's **Size** (width and height, with a lock beside the title that keeps its shape, also when you drag its handles), a video's file name, its **Playback…** window (play it, drag the start and end bars or type the times to trim it, **Add Skip** to leave parts out, **Loop** to start again at the end, for motion backgrounds, and its **volume**: 50% as recorded) and **Brightness**, the layer order (icon buttons: Bring to Front, Bring Forward, Send Backward, Send to Back; hover over a symbol button to see what it does) and the selected elements' settings: a text box's font, size or **Autosize** (fill the box, optionally between a **Min** and **Max** size), **All caps**, weight, italic/underline/strikethrough, alignment (left, center, right, justify), vertical position (top, middle, bottom) and color (parts of a box can be styled differently, such as a smaller author line); and for every element a background (fill), outline (width, solid/dashed/dotted, color) and corner radius (not for circles, triangles, stars and hearts). With several selected, settings that differ say "Multiple", and changing one changes them all. Number fields apply on Enter (or when you leave them) and have up/down arrows. Right-click a slide → **Disable Slide** to keep it from going live. Colors take a hex code (`#RRGGBB`, or `#RRGGBBAA` for see-through) or come from the color wheel button. Fonts are the bundled ones plus your computer's own.
- **ProPresenter playlists.** **File → Import Playlist → ProPresenter Playlist…** opens a `.proplaylist` (exported from ProPresenter) in place of the open playlist, after offering to save it; headers become dividers.
- **Drop files on the window.** Drop ProPresenter songs or library folders, OpenPresenter decks (`.opd`) or `.txt` files (added to the library), or a `.proplaylist` or `.opp` (opened). Not on Linux/Wayland; use the File menu there.
- **Deck defaults.** **Settings → Deck** sets the aspect ratio and fade time new decks start with (New Deck, Import to Library). Existing decks keep their own.
- **Tidy a presentation.** The **⋯** next to an item's title renames it, adds it to the library or removes it from the presentation. Right-click a slide to add a slide after it, duplicate, copy, paste or delete it (a left click still puts it live).
- **Playlist tab.** The sidebar's **Playlist** tab lists every deck and divider in order; click one to scroll to it (the live slide doesn't change). Drag entries to reorder the playlist. Right-click one to rename, recolor (dividers), add to the library (decks) or delete it; or select it and press **Enter** to rename it in place. Its **+** adds a new deck ("Untitled", one blank slide) or a **divider** (a colored bar with large text) after the selected entry.
- **Selecting slides.** In the Show grid a click puts a slide live (it isn't selected, so it can't be deleted by accident). **Shift**-click selects a range from the last clicked slide and **⌘**-click (Ctrl-click on Windows/Linux) adds or removes single slides, without going live; **⌘A** (Ctrl+A) selects every slide of the playlist or open deck; a selected live slide shows the violet selection outline inside its red border. ⌘C / ⌘V / ⌘D / Delete then copy, paste (after the last selected or clicked slide), duplicate or delete the selection; right-clicking a selected slide does the same (⌘Delete, or Delete on Windows and Linux, deletes). Right-click → **Apply Theme…** gives the selected slides a theme's look: pick the theme (with a preview); everything on them except their text is removed (⌘Z undoes it). **Drag** a slide (in the grid or the editor's slide list) to move it, within its deck or into another; dragging a selected slide in the grid moves the whole selection. A drag never puts a slide live.
- **Following along.** Stepping through the show with the arrow keys (or Space, Page Up/Down) scrolls the grid so the live deck is at the top, and keeps the live slide in view in a long deck.
- **Disabled slides.** Right-click slides → **Disable Slide(s)** to keep them from going live: they're dimmed with a crossed-out eye, a click doesn't put them live, and the arrow keys skip them. **Enable Slide(s)** turns them back on.
- **Slide labels (sections).** Right-click selected slides → **Set Label…** to give them a label (Verse 1, Chorus…) and a color, or **Remove Label**. Neighboring slides with the same label form a section: each gets a colored strip under its card, and the first shows the label. The **Slide Label** field at the top of the editor's Slide tab changes the slide being edited. Labels show only in the operator window, never on screen, and library decks keep them.
- **Duplicating decks.** Right-click a deck in the Playlist tab or the library → **Duplicate** makes a copy called "Title [1]" (then [2], [3], …).
- **Reflow.** The sidebar's **Reflow** tab lists the text of every slide the grid shows, one field per text box, under each deck's title and each slide's number and section. Fix typos and change words there without changing how anything looks: edits apply a moment after you stop typing. **Insert Slide Break** (or ⌘Enter) splits the slide at the cursor into two that look the same; **Backspace** at the very start of a slide's field joins it onto the slide before. ⌘Z undoes, without leaving the field.
- **Undo and copy.** ⌘Z / Ctrl+Z undoes any change to the playlist (or the opened library deck); ⌘⇧Z (Ctrl+Y on Windows and Linux) redoes. Every key can be changed in **Settings → Hotkeys → Commands**. In the Edit tab, ⌘C / ⌘V / ⌘D copy, paste and duplicate the selected element, or the selected slide if you last clicked the slide list (the **+** above the list adds a blank slide); ⌘Delete (Delete on Windows and Linux) deletes it. ⌘X cuts (copy, then delete) in both tabs. The **Edit** menu has the same actions (Undo, Redo, Cut, Copy, Paste, Duplicate, Delete) for whichever tab is open; they have no shortcuts listed so that ⌘C/⌘V keep working in text fields.
- **Window menu.** Minimize (⌘M), Zoom and Enter Full Screen (⌃⌘F); on macOS also Fill, Center, Move & Resize, Full Screen Tile and moving the window to another display.
- **Save.** **File → Save** writes a presentation file (`.opp`): one small, compressed, self-contained file per presentation that you can copy or email. Once it has a file, it is **autosaved** every 15 seconds while it has changes (**Settings → Saving** turns this off or changes the time). **File → Open…** opens one (**File → Open Recent** lists the last 10, and the one open when you quit opens again next time; **File → Export Playlist → OpenPresenter Bundle** makes an `.opb` with the playlist's videos too, which **File → Import Playlist** opens as a new playlist on another computer), or pass it on the command line: `openpresenter Sunday.opp`.
- **Make props and themes** in the **Overlays** tab (⌘3). Props are ready-made overlays, such as a logo or a lower third; themes set how imported songs look. Pick **Props** or **Themes** at the top of the left sidebar and click **+** to add one, then design it like a slide, with the same tools as the Edit tab. Its name and aspect ratio are at the top of the toolbar. Right-click one to copy, paste, duplicate or delete it (copies go to the end of the list; props paste only into Props, themes only into Themes). Both are kept in the library. On a theme, select a text box and check **Receive text input from import** (under Config) and set how many **Lines** it holds (the box then shows "Text" once per line and can't be typed into). When you import `.txt` songs, a dropdown asks which theme to use, with a preview of a middle slide, and each slide copies the theme with the song's lines in that box. **Screens** are made the same way, and give a display its own look: choose one for each display in **Settings → Displays** (or Default). A screen's elements are drawn over the live slide, or with **Hide slide content** without the kinds of slide elements it hides (text boxes, shapes, images, videos, or **Select All**: on their own, on black); select a text box on a screen and set **Config → Content** to show all the text of the current, previous or next slide (for example a rear projector with just the lyrics and what comes next). **Override fade time** gives a screen's displays their own fade time. Each element of a screen can have a **Class** name for macros (see **Macros**). Macros put props on screen (see **Macros**).
- **Macros** (⌘4). Build a macro by snapping blocks together, as in Scratch: drag blocks from the palette on the right onto the grid (drag empty grid to select several; right-drag or scroll to pan; pinch or ⌘-scroll to zoom). Blocks under **When this macro runs** run in order: **forward / back X slides**, **black screen** and **clear screen** on every display or one, **wait X seconds**, **repeat X times** (drop blocks inside it), **overlay prop** / **remove prop** (on one display or all; **remove all props**), **start macro**, **start macro X and wait for finish** and **end macro**, **forward / back X decks**, **set display X to screen X**, and **set class X text boxes to Y** and **hide / show class X elements** (screens' elements with that **Class** name, on the outputs until OpenPresenter restarts), and **set audio output volume**, **set monitoring volume** and **set this slide's volume** to X % (the slide's lasts until another slide goes live). **Timers**: **create timer** names one (drag its round timer out into other blocks), **count down for 5:00** or **until 11:00 AM** (each also **and keep going**, as overtime), **stop**, **pause**, **resume**, **add time**, **When timer ends**, **timer is done / is running** for **if**, and **join** for text with a timer; **set class X text boxes to** a timer (or a join) shows it on screens, counting every second. **if** and **if … else** run blocks when a condition holds: drop an **is** / **is not** block into one, and **display**, **prop** or **screen** variables into its sides ("prop is currently overlaying display", "display is set to screen"). Variables also go into matching menus. A prop's **Fade (s)** in the Overlays tab sets how fast it fades on and off; a black display hides props. Click a number to type it, or a display to choose it; hover a block to see what it does. ⌘Z / ⌘⇧Z undo and redo changes to a macro. **+** adds a macro with a name and symbol; right-click one to pin it, change its symbol, rename, duplicate or delete it. Pinned macros show in the Show tab's Macros area (a grid or list, **Settings → Macros**): click one to run it. It lights up violet until it is done. **Settings → Hotkeys → Macros** gives a macro a key that runs it even while another app is in front: click its key field and press the keys (Esc cancels). **Settings → Hotkeys → Commands** changes the keys of OpenPresenter's own commands (Undo, Copy, Next Slide, New…), starting from the usual ones for your system, and gives keys to menu items that have none.
- **Credits.** **Settings → Credits** lists the libraries, components and fonts OpenPresenter is built with; click a name to open its home page.
- **Run the show** in the **Show** tab (⌘1): click a slide to put it live, or use the keys below. Opening a presentation puts nothing on screen until you choose a slide.

| Key | Action |
|---|---|
| →, Space or Page Down | Next slide |
| ← or Page Up | Previous slide |

Presentation clickers work too: most send Page Down / Page Up. The keys also work when an output window has focus. `Esc` there does nothing on purpose: only the operator (or the ✕) closes the output.

**Quitting** the operator closes the output engine too. If the operator **crashes**, the projector keeps showing the current slide; start the operator again and it picks up where it was. If the output engine crashes, the operator restarts it on the same slide.

For troubleshooting, `./target/release/openpresenter-output --list-displays` prints the displays and their screens. Logs: run the operator from a terminal (`--debug` for detail); the output engine's log is `openpresenter-output.log` in the temporary folder.

### Building the installers

You can build the same installers that are attached to OpenPresenter's releases. Each system builds its own; the files land in `dist/`. Replace `1.0.0` with the version you are building. Details (what goes in, signing the macOS app, publishing a release) are in [`packaging/README.md`](packaging/README.md).

**macOS** (`OpenPresenter-1.0.0-macOS.dmg`, one app for Apple Silicon and Intel Macs):

1. Install Rust and both Mac targets: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
2. Install the **official GStreamer** for macOS from [gstreamer.freedesktop.org/download](https://gstreamer.freedesktop.org/download/): both the **runtime** and the **development** package, the universal ones. (Homebrew's GStreamer, fine for development, can't be bundled into an app.)
3. Install the tools: `brew install pkgconf librsvg`.
4. Run `packaging/macos/build-app.sh 1.0.0`. Unsigned unless you set the signing details described in `packaging/README.md`.

**Windows** (`OpenPresenter-1.0.0-Windows-Setup.exe`), on 64-bit Windows 10 or 11:

1. Install Rust with the MSVC toolchain (rustup's default on Windows, with Visual Studio Build Tools' "Desktop development with C++").
2. Install the **official GStreamer** for Windows (MSVC 64-bit): both the **runtime** and the **development** installer, choosing **Complete**.
3. Install [Python 3](https://www.python.org), [Inno Setup 6](https://jrsoftware.org/isinfo.php) and pkg-config (for example `choco install pkgconfiglite`).
4. In PowerShell, point the build at GStreamer (adjust the folder if it was installed elsewhere):

   ```powershell
   $gst = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
   $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig"
   $env:PATH = "$gst\bin;$env:PATH"
   ```
5. Run `pwsh packaging\windows\build-installer.ps1 -Version 1.0.0`.

**Linux** (`OpenPresenter-1.0.0-Linux-x86_64.AppImage`), on 64-bit Ubuntu 22.04 (the AppImage runs on that and newer systems; build on the oldest you want to support):

1. Install Rust.
2. Install GStreamer and the tools:

   ```sh
   sudo apt-get install libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
       gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
       gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x librsvg2-bin curl
   ```
3. Run `packaging/linux/build-appimage.sh 1.0.0`.

### Checks (same as CI)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check        # needs: cargo install cargo-deny
```

## Contributing

Read [`CONTRIBUTING.md`](docs/CONTRIBUTING.md) and [`CLAUDE.md`](docs/CLAUDE.md) first. It holds the development rules for this project, whether you are a person or an AI assistant: code style, testing, documentation and the one-step-at-a-time workflow. The current phase is in [`development_plan.md`](docs/development_plan.md). Please only work on that phase.

## License

OpenPresenter is free software under the **GNU General Public License v3.0** (GPL-3.0-or-later). It is a non-profit project.

*OpenPresenter is not affiliated with Renewed Vision (ProPresenter) or CCLI (SongSelect). Those names are used only to describe compatibility.*
