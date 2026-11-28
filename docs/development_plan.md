# OpenPresenter — Development Plan

This plan splits OpenPresenter into small phases. **Each phase is finished, tested and tagged before the next one starts.** Nothing from a later phase gets built early, even if it seems easy.

Every phase has:
- **Goal**: what the phase is for, in one sentence
- **In scope**: what gets built
- **Out of scope**: what does *not* get built yet, even if tempting
- **Done when**: concrete exit criteria. All must be true to close the phase.

When a phase is done: tick its criteria, tag the release, update `features.md`, and move the **Current phase** marker.

How much manual testing a release needs depends on whether it is public. See **Releases and testing** below.

---

## Current phase: **Phase 12 — First real release**

Phase 11 is done (`v0.11.0`). Phase 12 is designed with the owner before any code, with extensive testing by users.

---

## Performance budgets

These hold from Phase 1 onward. A change that breaks one is a bug.

During development, measure them on whatever hardware the developer has and note the numbers. Before a **public release** they must also be confirmed on the reference hardware (see **Releases and testing**).

| Metric | Budget |
|---|---|
| Cold launch to usable window | < 1 s (excluding OS overhead) |
| Keypress to transition start | ≤ 1 frame |
| Transitions | Steady 60 fps on reference hardware |
| CPU/GPU when idle (nothing animating) | Near zero: render on demand only |
| Memory (operator + output, typical library) | Target < 300 MB |
| Installed app size (version 1) | < 100 MB (the owner's goal; checked when packaging) |

**Reference hardware**
- *Potato (Windows):* ~2015 Intel laptop, integrated graphics (Intel HD 5xx class), 8 GB RAM, Windows 10
- *Potato (macOS):* ~2015 Intel Mac, integrated graphics, macOS 10.15 Catalina (the oldest supported, ADR-0089)
- *Church booth:* iMac Pro (Intel), macOS Sequoia. This is the first real deployment target.

---

## Releases and testing

Testing every platform by hand for every phase isn't practical for a one-developer project, so manual testing depends on the kind of release.

**Pre-releases**: the `v0.N.0` tag at the end of each phase before 1.0.
- CI passes on macOS, Windows and Linux: build, tests, clippy, rustdoc, `cargo deny`, and the macOS Intel build.
- The phase's features are tested by hand on at least one platform the developer has, and that platform is named in the PR and the changelog.
- Performance budgets are measured on that machine, and the numbers are recorded.

**Public releases**: `v1.0.0` and every release after it that users are told to install.
- Everything required for a pre-release, plus:
- Tested by hand on **every supported platform**: macOS (Intel and Apple Silicon), Windows and Linux (X11 and Wayland).
- All performance budgets confirmed on the **reference hardware** above, including the church iMac Pro with its real projector.
- Anything a phase deferred to "public release testing" is checked.

---

## Phase 0 — Foundation

**Goal:** A clean, well-organized repository that every later phase builds on.

**In scope**
- Git repo, GPL-3.0 `LICENSE`, `.gitignore`
- Cargo workspace with empty crates: `protocol`, `model`, `slide-render`, `library`, and the binaries `apps/output`, `apps/operator` (each prints its name and exits)
- `rust-toolchain.toml` selecting stable Rust; `rustfmt.toml`; workspace clippy lints
- GitHub Actions CI on macOS, Windows and Linux: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`
- `cargo-deny` configured to check licenses (GPL-compatible only) and advisories
- `README.md`, `CLAUDE.md`, `features.md`, `development_plan.md`, `docs/decisions/` with ADR template and ADR-0001 (record the stack choices)

**Out of scope:** Any real functionality.

**Done when**
- [x] Workspace builds, passes fmt/clippy/tests/rustdoc locally (verified on Linux and macOS Apple Silicon)
- [x] `cargo build` and `cargo test` pass on all three OSes in CI
- [x] CI fails on unformatted code or clippy warnings (verified with a deliberately bad PR)
- [x] `cargo deny check` passes in CI
- [x] ADR-0001 records the stack and the two-process architecture
- [x] Tagged `v0.0.1`

---

## Phase 1 — Words on a screen

**Goal:** Lyrics appear on a projector smoothly. This is the heart of the app, built and tested on its own.

**In scope** (output engine only, `apps/output`)
- `model`: minimal `Slide` type (text only)
- `slide-render`: lay out text with cosmic-text and draw it with tiny-skia into an RGBA image; auto-fit text to the slide; white text on black
- Output window: winit + wgpu, fullscreen on a display picked by command-line flag (`--display N`), `--list-displays` to print them
- Load slides from a plain text file passed on the command line (blank line = new slide)
- Keyboard: → / Space next, ← previous, `C` clear, `B` black, `Esc` quit (temporary: Esc stops quitting in Phase 3, when the operator controls the output's lifetime)
- Presentation clickers: Page Down / Page Up move between slides, `.` toggles black
- Crossfade between two cached textures; pre-render the next slide ahead of time
- Render on demand (redraw only during transitions or changes)
- Keep the display awake while running
- On-screen debug overlay (frame time) behind a flag; startup time logged
- Snapshot tests for `slide-render` (render to PNG, compare)

**Out of scope:** Operator UI, multiple displays, styling, backgrounds, video, saving anything.

**Done when**
- [x] CI passes on macOS (Apple Silicon and Intel build), Windows and Linux
- [x] Tested by hand on macOS Apple Silicon (M1 Pro MacBook Pro) with a real projector: keys, presentation clicker and keep-awake work
- [x] Smooth crossfades on that machine: steady 75 fps on a 75 Hz projector, ~0.3 ms of work per frame
- [x] Meets the launch and idle budgets on that machine: first slide on screen ~290 ms after launch, 0% CPU when idle
- [x] Tagged `v0.1.0` (pre-release)

*Deferred to public release testing (Phase 12): running on Windows, Linux and Intel macOS, 60 fps on the reference hardware, and the church iMac Pro with its real projector. These were the original Phase 1 criteria before the "Releases and testing" policy.*

---

## Phase 2 — Many displays

**Goal:** Output to any number of connected displays, reliably.

**In scope**
- One window + wgpu surface per display, sharing one GPU device
- Logical *screens* (e.g. "Audience") mapped to one or more physical displays
- Hotplug: detect connect/disconnect and restore assignments by display name
- Persist display assignments in a small config file
- Wayland: fullscreen-on-display requests, re-requested after hotplug

**Out of scope:** Different content per screen (all screens show the same thing for now), UI for assignment (config file + CLI is fine).

**Done when**
- [x] Same slide shows on 3+ displays at once with in-sync transitions. *Tested on macOS (M1 Pro): built-in 120 Hz screen, 75 Hz projector and 60 Hz AirPlay TV, all showing the same blend mid-fade. Fades run at the slowest display's rate (see ADR-0004).*
- [x] Unplugging and replugging a display restores its output without restarting. *Tested by the owner on macOS with a projector: the slide comes back on its own.*
- [x] Tagged `v0.2.0` (pre-release, tagged by the owner when this phase is merged)

*Pre-release testing was on macOS only. The Wayland fullscreen-on-output behavior and the Windows and Linux display names are built but not yet run there; they are covered by public release testing (Phase 12).*

---

## Phase 3 — Protocol & operator window

**Goal:** A real UI that controls the output engine over the shared protocol.

**In scope**
- `protocol`: versioned `Command` and `Event` enums (serde), with a handshake carrying the protocol version
- Local socket transport (`interprocess`) between `operator` and `output`
- The operator launches the output engine and reconnects if it restarts
- **The output's lifetime follows the operator.** Quitting the operator normally closes the output engine too. If the operator *crashes*, the output keeps showing the current slide until the operator restarts and reconnects.
- `Esc` no longer quits the output engine. Closing the output is the operator's job, so a stray key press during a service can't take the projector down.
- **Presentation files (`.opp`):** the app's own file type, one self-contained file per presentation (no central database). It holds a list of items (such as songs), each with its slides. The slide data is compressed as small as possible, and the container is designed so images and video can be stored in it later. File menu: New, Open, Save, Save As, and Import Text (a `.txt` file becomes a new item). The operator owns presentations and sends them to the output; the output never opens files.
- Slint operator window with three tabs:
  - **Show:** previews of every slide (scaled-down cached images), click or keys to go live, live indicator. No Clear / Black buttons (the owner moved clear and black to macros, later). Right sidebar: on top, a preview of what one display shows, with arrow buttons to switch displays; below it, a "Macros" area marked "coming soon" (macros come later).
  - **Edit:** a placeholder, to be designed in Phase 4.
  - **Settings:** categories in a **left** sidebar. The first category is **Displays**: a list of added displays with Remove buttons, and **Add display…**, which rings the pointed-at display in red and then asks for confirmation within 15 seconds (ADR-0007). It replaces the Phase 2 command-line display assignment.
- **Display safety** (ADR-0007): a display added without confirmation is removed again by the output engine after 15 seconds, and moving the mouse over an output window shows a ✕ that removes that display. No combination of settings can lock the user out.
- Keyboard shortcuts for live control (next and previous, including clicker Page Down / Page Up), in the operator and on the output windows. `Esc`, C, B and `.` do nothing
- The output engine's command line shrinks to `--list-displays`, `--debug` and `--help`; everything else goes through the protocol

**Out of scope:** Library, editing, playlist editing (reordering or removing items), macros, networking beyond the local machine.

**Done when**
- [x] Killing the operator leaves the current slide on the projector. *Tested on macOS (M1 Pro) with a projector.*
- [x] Quitting the operator normally closes the output engine. *Tested on macOS with ⌘Q.*
- [x] `Esc` on the output window does not quit it. *The output ignores `Esc`, window close and ⌘Q by design (ADR-0005); covered by a unit test.*
- [x] Restarting the operator reconnects and shows the current live state. *Tested on macOS: the restarted operator took over the open presentation and the live slide.*
- [x] Tagged `v0.3.0` (pre-release, tagged by the owner when this phase is merged)

*Also tested on macOS: the output engine is restarted on the same slide after a crash; an unconfirmed display is removed after 15 seconds (ADR-0007). The owner checked the new operator design by hand. Pre-release testing was on macOS only (see Releases and testing).*

---

## Phase 4 — Library & editor

**Goal:** Decks live in one library where they can be found, organized and edited, and every setting lives in one local database.

*Re-planned with the owner at the start of the phase. Presentations stay self-contained `.opp` files (Phase 3); the library is one database inside the app, not a folder of song files.*

**In scope**

*Part 1: database and library*
- **One local SQLite database** (`openpresenter.db` in the OS settings folder) for all local data: the library, categories, display setup and user settings. Both apps open it; `displays.toml` is retired (ADR-0008).
- **One library** of decks. Each deck is in one category (or none); categories are created, renamed and deleted in Settings.
- **Library sidebar** on the left of the Show tab, which expands and collapses: search as you type over titles and lyrics, a category filter (All, then each category), a click opens the deck (with a "Back to presentation" bar), and right-click offers Add to Presentation, Rename, Change Category and Delete. *(Changed by the owner during Part 2: a click used to add the deck.)*
- **Adding decks:** File → Import Text puts decks into the library (not the presentation). Each item in an open presentation has a + to add it to the library. Adding asks for a category. A deck whose title already exists (ignoring capitals and extra spaces) asks: Overwrite / Keep both / Skip, with "do this for all" for many.
- **Settings → Library:** categories, **Clear library** (after an "Are you sure?"), and **Export / Import** of whole libraries as `.oplib` files (the `.opp` container design).
- Settings → Displays shows an added but unplugged display in red with **[DISCONNECTED]**.

*Part 2: the slide editor* (designed with the owner, ADR-0009)
- **Slides are made of elements** (ADR-0010): text boxes and, as a first shape, rectangles, in layer order. Each text box has its own style: font, size or **Autosize**, color (with opacity), weight, italic, underline, strikethrough and alignment (including justify). A rectangle has a fill, an outline (width, solid/dashed/dotted, color) and a corner radius. Colors come from a hex box or a color wheel. Each presentation (and library song) has a **slide size** (16:9, 16:10, 4:3); screens of another shape show black bars.
- **Fonts:** a bundled set of OFL fonts plus the user's system fonts, loaded only when needed. A missing font falls back to Noto Sans, and the editor says so.
- **The Edit tab:** a left sidebar scrolling through every slide of the open presentation (or the viewed library deck) to choose one; the slide in the center, where elements are added (**Add Element**), selected, moved, resized, reordered, deleted and (text) typed into directly; a right toolbar for the slide size, layer order and the selected element's settings. Changes to a library deck are saved to the database directly.
- **Item menu (⋯)** next to each item's title on the Show tab, replacing the +: Rename, Add to library, Remove from presentation.
- `.opp` format 2, protocol version 2 and database schema 2; older files are not converted before 1.0.

- *Renamed by the owner during Part 2* (ADR-0012): songs are called **decks** (any group of slides: a song, sermon notes, later videos), in the UI, docs and code.
- *Added by the owner during Part 2* (ADR-0011): **undo/redo** of every change to the playlist or opened library deck; **copy, paste and duplicate** of elements and slides (⌘C/⌘V/⌘D); **add and delete slides** (Edit tab and right-click in the Show grid); the Show sidebar gets tabs: **Library**, **Playlist** (decks and dividers in order; a click scrolls to the deck; + adds a deck or a **divider** with a name and color) and **Reflow** (coming later).

- *Added by the owner during Part 2:* selecting several slides in the Show grid (Shift-click a range, ⌘-click single slides; a plain click still goes live) with ⌘C/⌘V/⌘D/Delete there; in the Playlist tab, right-click to rename or delete, Enter to rename in place, and **drag to reorder** decks and dividers (moved here from Phase 5); tabs restyled to sit on a line, the selected tab joined to it.

- *Added by the owner during Part 2* (ADR-0013): **All caps** for text boxes; a **background and outline** for text boxes; the editor's toolbar split into **Deck** (aspect ratio and fade time, per deck) and **Slide** tabs; **selecting several elements** (⌘-click, or a dragged box) and changing their common settings together; **Settings → Deck** for the aspect ratio and fade time new decks start with.

**Out of scope:** SongSelect and PowerPoint import (later phases; they will also add to the library), reordering slides by dragging (Phase 5), Reflow, per-character styling, images and video on slides.

**Done when**
- [x] A 1,000-deck library opens within the launch budget. *Measured on macOS (M1 Pro): 0.3 ms (`benchmark_a_thousand_decks`).*
- [x] Search results update as you type with no visible lag. *Measured: 1.1 ms or less per search over 1,000 decks.*
- [x] A library survives export, Clear and import with nothing lost. *Automated: database export and `.oplib` round-trip tests.*
- [x] In the editor, text boxes and rectangles can be added, typed into (text), moved, resized, restyled (every option above), reordered and deleted, and the projector shows the result
- [x] A slide in a system font shows correctly; with the font missing it shows Noto Sans and the editor says so. *Automated: renderer fallback test.*
- [x] A 4:3 presentation shows with black bars on a 16:9 display. *Automated: renderer black-bar tests.*
- [x] Editing a library deck saves it to the library
- [x] Undo and redo step back and forth through editor and playlist changes
- [x] Slides and elements can be copied, pasted, duplicated, added and deleted
- [x] The Playlist tab scrolls to a deck without changing the live slide, adds decks and dividers, renames them in place and reorders them by dragging
- [x] Several slides can be selected in the Show grid and copied, pasted, duplicated or deleted together
- [x] Each deck has its own aspect ratio and fade time; new decks start with the Settings → Deck defaults
- [x] Several elements can be selected and changed together; text boxes have all caps, a background and an outline
- [x] Tagged `v0.4.0` (pre-release, tagged by the owner when this phase is merged)

*The owner tried the Phase 4 features by hand on macOS (M1 Pro) as they were built, and asked for the changes recorded above. The developer checked each step's window in screenshots, but could not click or type. Pre-release testing was on macOS only (see Releases and testing).*

---

## Phase 5 — Polishing and UX Design

**Goal:** Make the interface as clean and easy to use as possible for what the app does today, and run a whole service smoothly from one playlist.

*Renamed by the owner from "Playlists (service order)"; the playlist items below stay in this phase.*

*Planned with the owner after Phase 4. The details of each item below are designed with the owner at the start of the phase, before any code.*

**In scope**
- Builds on the `.opp` presentation file from Phase 3 (create, save and reopen already work there)
- Reorder slides by drag and drop (reordering decks and dividers moved to Phase 4). Built: in the Show grid and the editor's slide list, within a deck or into another deck (scaled to its aspect ratio, as when pasting); dragging a selected slide in the Show grid moves the whole selection; a drag never puts a slide live.
- *Removed by the owner at the end of the phase:* blank/black items.
- Move through the entire service with the keyboard alone, crossing item boundaries. *Added by the owner:* the Show grid follows the live slide (its deck scrolls to the top; a long deck keeps scrolling so the live slide stays in view).
- **Slide labels and colors (sections):** label a run of slides in a deck (for example Verse 1, Verse 2, Chorus) and give it a color (Verse 1 green, Verse 2 orange, Chorus red, …). The label shows only on the first slide of the section; the slides after it share its color. Decided with the owner:
  - Sections are part of the deck, so they're **saved in library decks too** and come along when a deck is added to a playlist.
  - They show **only in the operator window** (the Show grid and the editor's slide list), never on the projector.
  - They're set **in a field in the editor**, and also by **selecting several slides and right-clicking** them.
  - **No presets** for now: the user types the label and picks the color.
  - Built (ADR-0015): the editor field (at the top of the Slide tab) changes only the slide being edited; right-click offers Set Label… and Remove Label; a section shows as a colored strip under each card, with the label on the first.
- **A friendlier, better-looking editor toolbar:** the Edit tab's right-hand toolbar redesigned (layout, grouping, spacing, controls). The owner's design: sections Layer, Font, Layout, Background and Outline with dividers; every control the same width; more spacing; a searchable font dropdown; color fields are a swatch (click it for the wheel) and the hex code.
- **Tooltips:** hovering over settings and buttons (the editor toolbar, icon buttons, the sidebar, Settings) explains what they do.
- **The OS menu bar:** reworked so it is useful and tidy (it is clunky and not very functional today). Designed with the owner (ADR-0014): File → Import to Library ▸ Text File / SongSelect / PowerPoint (the last two grayed out as "coming soon"); Edit with Cut, and every Edit item working in the Show tab too; a Window menu like Finder's, with full screen in it.
- **Fix:** justify alignment doesn't work correctly (found in Phase 4 testing). A regression test comes before the fix.

**Out of scope:** Media items (come with video), ProPresenter playlist import, arrangements (the order sections are sung in), the Reflow editor (Phase 10), macros (Phase 11).

**Done when**
- [x] A full mock service can be run start to finish with only the keyboard. *Run by the owner on macOS.*
- [x] Slides can be grouped into labeled, colored sections (from the editor, or by right-clicking selected slides); only the first slide of a section shows its label; sections are kept in library decks and never shown on the projector
- [x] The owner approves the reworked menu bar
- [x] The owner approves the redesigned editor toolbar
- [x] Settings and buttons explain themselves with tooltips. *The owner confirmed they are everywhere wanted.*
- [x] Justified text fills each wrapped line to both edges (covered by a test)
- [x] Slides can be reordered by dragging. *Automated: the move's order and no-op cases; tried by the owner.*
- [x] Tagged `v0.5.0` (pre-release, tagged by the owner when this phase is merged)

*The owner tried the Phase 5 features by hand on macOS (M1 Pro) as they were built. Pre-release testing was on macOS only (see Releases and testing).*

---

## Phase 6 — ProPresenter import

**Goal:** A church can bring its ProPresenter 7 library over.

**In scope**
*Planned with the owner at the start of the phase (ADR-0016). No sample files were available yet, so the groundwork is built and tested with files made in code; real files come later.*

- `import-propresenter` crate using `prost` and the MIT-licensed community `.proto` definitions (the few messages we read are written out by hand, with attribution; no `protoc`)
- Extract slide text from embedded RTF (plain text + line breaks), groups as slide labels, the arrangement's slide order, metadata (title, author, copyright, CCLI number). Song details are kept on decks (format 4, protocol 4, database schema 6) and editable in the Deck tab.
- *Added by the owner after trying real files* (ADR-0017): **layout and styling** come over (positions, fonts, sizes, colors, ALL CAPS, backgrounds, parts styled differently, vertical alignment; format 5, protocol 5), and **every label gets a color** (same-named groups, else violet / blue / red / green in turn, never matching a neighbor).
- *Added by the owner:* **styling selected characters in the editor**, typing on the styled text itself (ADR-0018).
- *Added by the owner:* **disabled slides** that never go live and are skipped, as in ProPresenter, kept on import (ADR-0019).
- *Added by the owner:* **deck files (`.opd`)**: export from the library, import from the File menu or by dropping (ADR-0020).
- **Library:** File → Import to Library → ProPresenter Library Folder… and ProPresenter Songs…; report what could not be imported
- *Added by the owner:* **playlists:** File → Import Playlist → ProPresenter Playlist… opens a `.proplaylist` in place of the open playlist (headers become dividers)
- *Added by the owner:* **drag and drop:** drop `.pro` files, library folders, `.proplaylist`, `.opp`, `.opd` or `.txt` files on the window and each is handled as its menu item would
- Tests against real sample `.pro` and `.proplaylist` files: the owner's samples are copyrighted, so they stay off the repository and run when `OPENPRESENTER_PROPRESENTER_SAMPLES` names their folder; the committed tests build ProPresenter files in code
- *Added by the owner:* the bundled fonts are **one folder shared by both programs** (ADR-0021), and release builds **strip symbols**

**Out of scope:** Importing ProPresenter media, shadows, letter outlines and line spacing (reported when found).

**Done when**
- [x] The church's real library imports with every song's text intact. *The owner's 8 sample songs, through the importer and in the app.*
- [x] A real ProPresenter playlist imports with its songs, in order, with headers as dividers
- [x] Unsupported content is reported clearly, never silently dropped. *Automated with files made in code; the owner's files had nothing unsupported.*
- [x] Dropping songs, a library folder or a playlist on the window imports them. *Tried by the owner on macOS.*
- [x] Tagged `v0.6.0` (pre-release, tagged by the owner when this phase is merged)

*The owner's sample song and playlist (8 real songs, 4 headers; copyrighted, so kept off the repository) import with all text, styling, groups, colors, arrangements and headers, and nothing reported missing. To repeat: set `OPENPRESENTER_PROPRESENTER_SAMPLES` to a folder of `.pro`/`.proplaylist` files and run `cargo test -p import-propresenter`. The owner tried every Phase 6 feature by hand on macOS (M1 Pro); pre-release testing was on macOS only (see Releases and testing).*

---

## Phase 7 — Text import (SongSelect lyrics)

**Goal:** Songs downloaded from SongSelect (and any lyrics text) can be added in seconds.

*Re-planned by the owner at the start of the phase (ADR-0022): SongSelect downloads lyrics as a `.txt` file, so instead of a SongSelect import the text import gets better, and the "SongSelect…" menu placeholder goes.*

**In scope**
- `import-text` crate: song lyrics become a titled deck with sections (Title, Verse 1, Chorus…) as labeled, colored slides; the CCLI footer fills in the song details; plain text imports as before
- Settings → Deck: lines per slide (1–8, default 2) and a Title slide (on by default)
- File → Import to Library → Text File… and drag-and-drop use it
- Tests on a SongSelect-style public-domain file, and on the owner's real downloads (not committed) via `OPENPRESENTER_TEXT_SAMPLES`

**Out of scope:** Connecting to SongSelect online (CCLI's API partner program is closed); ChordPro and `.usr` files (Future); repeating choruses (the file's order is kept).

**Done when**
- [x] A SongSelect lyrics download imports with its title, sections, slides and CCLI details. *The owner's real download, through the importer and in the app.*
- [x] Lines per slide and the Title slide setting change what imports make
- [x] Plain text without headers imports one slide per block, as before. *Automated.*
- [x] Tagged `v0.7.0` (pre-release, tagged by the owner when this phase is merged)

*Also in this phase: the font picker reads the bundled fonts from the shared folder too, instead of a second copy in the operator (ADR-0021 update). The owner tried the phase on macOS (M1 Pro); pre-release testing was on macOS only (see Releases and testing).*

---

## Phase 8 — Images, props, themes, PowerPoint and screens

**Goal:** Slides and screens look the way the church wants: pictures, quick overlays, imports in the church's own style, and a different look on each screen.

*Re-planned by the owner at the start of the phase. The phase has five parts, done in this order; each is designed with the owner when it starts, before any code.*

**Progress**

| Part | Status |
|---|---|
| 1. Images | Done (ADR-0023), tried by the owner on macOS; slides with large pictures are measured with the phase's other performance numbers before tagging |
| 2. Props | Done for this phase (ADR-0024, ADR-0025, ADR-0028); putting them on screen comes with Phase 11 (Macros) |
| 3. Import themes | Done for `.txt` imports and Apply Theme (ADR-0025 to ADR-0029), tried by the owner on macOS; PowerPoint imports don't use themes (owner's decision) |
| 4. PowerPoint import | Done (ADR-0030 to ADR-0033), tried by the owner on macOS with both PowerPoint and LibreOffice |
| 5. Per-screen looks | Done (ADR-0034 to ADR-0036), tried by the owner on macOS |

**In scope**
1. **Images** (designed with the owner, ADR-0023):
   - Pictures are **image elements** on slides (no separate background picture).
   - Only three kinds are stored: **SVG**, **animated GIF** and **WebP** (the smallest). Every other picture added (PNG, JPEG, single-frame GIF, BMP, TIFF, ICO, HEIC…) is **converted to WebP** automatically: lossy at quality 85, or lossless when smaller (flat graphics).
   - **All unnecessary metadata is stripped** automatically (camera, location, comments, editor data). Photos are turned upright first.
   - Pictures larger than **4K** are shrunk once when added.
   - **HEIC** (iPhone photos) uses the computer's own decoder (macOS now; Windows and Linux later).
   - Animated GIFs are **stored whole but shown still** until Phase 9 adds playback.
   - Pictures are **inside** `.opp`, `.opd` and `.oplib` files (self-contained) and in the library database, where they are **removed when nothing uses them** (a playlist's pictures leave once it is closed, unless its decks were added to the library).
   - Built: the editor's **+ Add Element → Image**; the `media` crate (conversion); pictures in the renderer; database schema 7. Slides name pictures; the output engine reads them from the database, never over the connection.
   - Added by the owner while testing: smooth dragging (no redraw while an element moves), **Shift** while resizing keeps the shape, pictures **dropped** on the Edit tab go onto the slide, **Width and Height** fields with a **shape lock** (on by default; it also keeps the shape when dragging handles, and the fields follow a resize live), **circles** (+ Add Element → Circle), and the Add Element menu sorted into shapes (Rectangle, Circle) and content (Text Box, Image).
   - Done. Slides with large pictures are measured against the performance budgets with the phase's other numbers, before tagging.
2. **Props (overlays):** like ProPresenter's props, ready-made overlays that can be thrown on screen and taken off quickly, over whatever is showing.
   - Built (ADR-0024, ADR-0025): the **Overlays tab** (⌘3) between Edit and Settings, laid out like the Edit tab, with Props, Themes and Screens in its left sidebar (screens say "coming soon"). **+** adds a prop: one slide, edited with the same editor and toolbar, with its own name and aspect ratio, kept in the library database (schema 8).
   - Built (ADR-0028): right-click a prop to **Copy, Paste, Duplicate** or delete it. Props and themes stay separate: a prop pastes only into Props.
   - Putting props on screen (over whatever is showing) is designed in **Phase 11 (Macros)**, as the owner decided.
3. **Import themes:** the user creates the format their `.txt` files are imported as (how imported slides look), and imports use it. (PowerPoint imports don't use themes: the owner decided they become pictures, ADR-0030.)
   - Built (ADR-0025): themes are made in the Overlays tab's **Themes** list exactly like props (one slide, name, aspect ratio, kept in the library database, schema 9).
   - Built (ADR-0026): a theme's text box can **receive text input from import** (its **Config** section), holding a set number of **Lines**. Only one box per theme can, and pasting or duplicating it never makes a second one (ADR-0028). Each imported slide copies the theme with the song's lines in that box, in its style.
   - Built (ADR-0027): the import box shows **"Text" once per line** and can't be typed into. Settings → Deck **Lines per slide is removed**: the theme's box decides (2 lines with no theme). Importing `.txt` songs offers the themes in a **dropdown** (No theme first) with a **preview** of a middle slide in the chosen theme.
   - Built (ADR-0028): themes can be copied, pasted and duplicated like props (only within Themes).
   - Built (ADR-0029): right-click slides → **Apply Theme…** gives existing slides a theme's look (keeping only their text, label and disabled state), with a preview and a warning; ⌘Z undoes it.
4. **PowerPoint import** (designed with the owner, ADR-0030): `.pptx` files become decks, **one picture per slide**; the contents can't be edited in OpenPresenter. No themes.
   - The slides are drawn by **Microsoft PowerPoint** if installed (macOS, Windows), else **LibreOffice** (any OS). Each saves the file as a PDF, and `hayro` draws each page 1920 pixels across. Without either app, an error offers **Get PowerPoint** and **Get LibreOffice** buttons.
   - Built: the `import-pptx` crate; File → Import to Library → **PowerPoint…** and dropped `.pptx`/`.ppt` files; pictures stored as WebP; the deck takes the slides' aspect ratio.
   - Built (ADR-0031, ADR-0033): **Settings → Deck → Drawn by** chooses PowerPoint or LibreOffice. Only an installed app can be chosen: choosing one that isn't offers a link to install it and goes back; with neither installed it says "No target".
   - Built (ADR-0032): an **Importing…** window with a spinner and **Cancel** (which stops PowerPoint or LibreOffice and imports nothing); on macOS, PowerPoint works in OpenPresenter's own temporary folder, since macOS doesn't let the app into PowerPoint's.
   - Tested on macOS with the owner's own file (not committed) through both PowerPoint (13 slides, 5 to 37 s depending on whether PowerPoint is already open) and LibreOffice (about 16 s), dropped into the app and through the menu, including Cancel and the missing-app messages. The Windows PowerPoint path compiles but hasn't been run yet (checked with the other platforms before the public release).
5. **Per-screen looks:** customize what each projector or screen shows: a custom view for the front projector, the back projector, a lobby TV, and so on.
   - Built (ADR-0034): **Screens** in the Overlays tab, made like themes (one slide, name, aspect ratio, copy/paste/duplicate, kept in the library database), and a **Screen** dropdown on each display in **Settings → Displays** (Default, or a screen).
   - Built (ADR-0035): a display with a screen shows the live slide with the screen's elements on top, or with **Hide slide content** only the screen's elements (for example the lyrics alone for a rear projector). A screen's text box can show all the text of the **current, previous or next slide**; each element of a screen can have a **class** name for Phase 11's macros. A screen can also **override the fade time** of its displays (ADR-0036). The output engine gets the screens through the protocol (`SetScreens`, protocol 11) and caches an image per slide, size and screen; the Show tab's preview shows the display's screen. Format 10, schema 12.

**Also built in this phase:** **Autosize Min and Max** sizes for text boxes (ADR-0028), and **⌘A** to select every slide (Show) or element (editor) (ADR-0029). Versions now: `.opp`/`.opd`/`.oplib` **format 9**, **protocol 9**, database **schema 9**.

**Out of scope:** Video and animated GIF playback (Phase 9), live cameras, background pictures behind slides (pictures are elements), gradient backgrounds and text shadows/outlines (Future unless the owner adds them), HEIC on Windows and Linux (Future).

**Done when**
- [x] Pictures can be added to slides (converted to WebP, or kept as SVG or animated GIF, without metadata), saved in files and the library, removed from the database when unused, and shown on screen
- [x] Slides with pictures still meet all performance budgets. *Measured on macOS Apple Silicon, release build: a slide filled by a 4K photo draws in 190 ms the first time and 79 ms after, on the output's background thread (slides are prepared ahead); crossfades are unchanged. The measurement is the `picture_slide_draw_time` test, run by hand.*
- [x] Props can be made and edited in the Overlays tab, kept in the library (putting them on screen moves to Phase 11)
- [x] Text imports follow an import theme the user made (PowerPoint imports are pictures instead, ADR-0030)
- [x] PowerPoint files import as decks (one picture per slide, drawn by PowerPoint or LibreOffice)
- [x] Each screen can show its own look (screens chosen per display: hide the slide, add elements, show the current/previous/next slide's text, own fade time)
- [x] Tagged `v0.8.0` (pre-release, tagged by the owner when this phase is merged)

*The criteria above are a first draft; each part's design with the owner fills in its details.*

---

## Phase 9 — Video, audio and autosaving

**Goal:** Play video and audio as backgrounds and as content, smoothly, on weak hardware; and never lose work to a crash or a forgotten Save.

*Audio and autosaving were added by the owner at the end of Phase 8 and designed with the owner during the phase. **Done**: every step below was built and tried by the owner on macOS (ADR-0037 to ADR-0057).*

**Decided with the owner** (ADR-0037): videos are **H.264 MP4**, converted automatically with **the computer's own encoder** (videos already H.264 are only rewritten without metadata), up to **4K**. They are kept once in a **media folder** next to the database (not in it), named by fingerprint, and never removed on their own (ADR-0040). Playlist files refer to them; **File → Export Playlist → OpenPresenter Bundle** bundles them (ADR-0052). A missing video shows a **placeholder**. **GStreamer** is used by the output engine (playback) and by the `media` crate in the operator (reading, thumbnails, converting). The app stays **under 100 MB**.

**Steps**
1. **Playing a video on a slide** — done, tried by the owner on macOS: a video element (+ Add Element → Video, or dropped); the media folder (database schema 13); the output engine plays it with GStreamer between the slide's under and over layers (one decoder for every display, composed on the GPU into the slide's image, so crossfades work as before), with sound on the default output; a placeholder elsewhere and when the file is missing. Format 11, protocol 12. *Known for later:* frames are converted to RGBA on the processor; converting on the GPU (from the decoder's own format) is the next performance step before the 1080p60 criterion is measured.
2. **Converting to H.264 in the background** — done (ADR-0038): H.264 videos are rewritten into MP4, others converted with the computer's own encoder (macOS VideoToolbox; Windows Media Foundation and others; Linux VA-API), shrunk to 4K, without metadata; one at a time, with a progress bar beside the output's status (details on hover); a video added again is found by its original file's fingerprint. The status shows a blue dot and "Output disconnected" when nothing is on a display.
   - Built (ADR-0039), being tried by the owner: an added video is copied into the media folder's `converting` folder and goes on its slide at once (it plays from the copy if it can), then converts in the background; when done, the copy is deleted and the slide plays the converted video (`MediaChanged`, protocol 13). A video that can't play shows a message in its place (wait for it to convert; or turn conversion on). **Settings → Video** turns conversion off (videos are then kept as they are). Videos keep the name of the file they were added from; schema 15.
   - Built (ADR-0040), being tried by the owner: a live video keeps playing its copy until its slide leaves the screen, then the copy is deleted; the video folder is tidied at startup after a crash (unfinished conversions start again); videos are never removed automatically, so **Settings → Video** shows the folder's size, opens it and purges it; **Settings → Debug** shows the output's frame-time overlay (protocol 14); the status dot is red for "Output disconnected". The editor's **VIDEO** section has **Loop** (also applied to a live video at once), and the overlay counts frames per second while a video plays.
   - Built (ADR-0041), being tried by the owner: a video's **Brightness** (50% is as recorded; format 12, protocol 15); "Video File Missing" when its file is gone; a gray box in the video's shape behind every message; video slides are no longer darkened by mistake. Conversion stays one at a time: the hardware encoder is the limit (measured).
   - Built (ADR-0042, ADR-0043), being tried by the owner: VIDEO → **Playback…** opens a window that plays the video (with sound) above a timebar, only between its start and end bars; drag the bars or type the times (m:ss.ss); **Loop** is there too. Done saves them, and the output plays only that part (format 13, protocol 16). A waiting copy stays while the Playback window uses it.
   - Built (ADR-0044), being tried by the owner: **skip sections** in the Playback window (Add Skip, drag or type their times, Remove Skip or Delete), played seamlessly on the output; the video's **file name** above Playback…; the editor shows a **poster** (the picture 1 s in, stored as a picture in the database) instead of the gray box. Schema 16, format 14, protocol 17.
   - Built (ADR-0045), being tried by the owner: a play sign on posters; the Playback window's **volume** slider (50% as recorded, 0% silent, 100% twice as loud) replaces Mute and is saved on the video; format 15, protocol 18.
3. **Export playlist with videos** — done (ADR-0052): **File → Export Playlist → OpenPresenter Bundle (.opb)** packs the playlist with its pictures and videos (missing videos are named first; without videos, Save As .opp is suggested); **File → Import Playlist → OpenPresenter Bundle** makes a new, unsaved playlist and copies its videos into the video folder. Missing videos show "Video File Missing".
4. **Choosing the sound device** — done (ADR-0046); playing, pausing and scrubbing during the show moved to later (see below): **Settings → Audio** has **Audio Output** (where slides' sound plays; a playing video moves at once) and **Audio Monitoring** (where the Playback window's preview plays); a device that isn't plugged in plays nothing, and is used again within 2 seconds of coming back (ADR-0047). Protocol 19. Settings is now **Configuration** (one page to scroll through, its sections as jump points) and **Connections** (Displays). **Settings → Video → Set max imported video resolution** converts larger videos down to the chosen size (ADR-0048).
5. **Audio on its own and animated GIFs** — done: any number of videos and **animated GIFs** move on one slide (ADR-0053, ADR-0054); measured with 25 videos, 25 GIFs, and 12 videos with 13 GIFs at 4K on an M1 Pro. **Sounds on slides** are built too (ADR-0055): an Audio element (an icon only the operator sees), converted to AAC, played while its slide is live, with the Playback window. Format 17, protocol 20. Sounds are then stored like pictures (ADR-0056): inside `.opp`/`.opd`/`.oplib` files, deleted when nothing uses them; a bigger icon. Format 18. Pictures, videos and sounds can also be **dropped into a slide** of the Show grid (ADR-0057).
6. **Autosaving** — done (ADR-0049): **Settings → Configuration → Saving** autosaves the open playlist to its file every 15 seconds (on by default; 5 to 3600 seconds), only when it has unsaved changes and a file whose folder is there (never-saved playlists and disconnected drives are skipped), in the background. Also built: **File → Open Recent** and reopening the last file at start (ADR-0051); library files (`.oplib`) carry their videos (ADR-0050, format 16).

The steps were refined with the owner as they came. The "Built (…), being tried by the owner" notes above were all tried and accepted.

**Moved to later** (the owner closed the phase without them; listed in `features.md`): transport controls during the show (play, pause, scrub, end behavior), a media bin with thumbnails, a low-frame-rate video preview in the operator's live preview, converting video frames on the GPU instead of the processor, and choosing hardware decoders explicitly (GStreamer already picks the computer's own decoder where it has one).

**In scope**
- GStreamer integration (`gstreamer-rs`) in the output engine; ADR for bundling and setup
- Hardware decoding per platform (VideoToolbox / D3D11 / VA-API) with software fallback
- Decoded frames uploaded to wgpu textures as a compositor layer
- Looping video backgrounds behind lyrics; foreground video items in playlists
- Animated GIFs play on screen (stored whole since Phase 8, shown still until now)
- Transport: play, pause, scrub, loop, end behavior; audio routed to a chosen device
- Media bin with thumbnails; low-frame-rate preview in the operator window
- Developer setup docs for GStreamer
- **Audio** (added by the owner): playing audio on its own as well as from videos, for example walk-in music before the service. Details to be designed with the owner: which formats, how audio items appear in the playlist, and how they are started, stopped, looped and faded.
- **Autosaving** (added by the owner): the open playlist is saved automatically, so a crash or a forgotten Save doesn't lose work. Details to be designed with the owner: when it saves (after each change, every few minutes or on quit), whether it saves into the file itself or a recovery copy, and how a recovered playlist is offered after a crash. Saving happens off the UI and render threads (performance budgets).

**Out of scope:** Live camera input, NDI.

**Done when**
- [x] 1080p H.264 loops behind lyrics at 60 fps output, with crossfades, on the developer's hardware (reference hardware is confirmed for the public release). *Tried by the owner on macOS (M1 Pro): a 1080p 60 fps video showed 60 frames per second on the overlay; 25 videos on one slide stayed smooth at 4K (ADR-0053).*
- [x] Audio plays on its own (not only from videos), to a chosen output device. *Sounds on slides (ADR-0055) play through Settings → Audio → Audio Output (ADR-0046).*
- [x] The open playlist is saved automatically, and work is recovered after a crash. *Autosave writes the playlist's own file (ADR-0049), and the file open at quit opens again at start (ADR-0051), as the owner designed; a never-saved playlist isn't autosaved.*
- [x] Tagged `v0.9.0` (pre-release, tagged by the owner when this phase is merged)

---

## Phase 10 — Reflow editor and snapping

**Goal:** Line elements up quickly in the slide editor, and edit a whole deck's text in one place (the sidebar's **Reflow** tab, a placeholder since Phase 4).

*Snapping was added by the owner at the start of the phase. **Done**: every step below was built and tried by the owner on macOS (ADR-0058 to ADR-0063).*

**Steps**
1. **Snapping in the slide editor** — done (ADR-0058); decided with the owner, as in Keynote and PowerPoint:
   - While **moving** elements, their edges and centers snap to the **slide's edges**, the **slide's center lines** (across and down), and **other elements' edges and centers**, once within a few screen pixels.
   - **Resizing** snaps the edge being dragged to the same targets.
   - **Holding ⌘** (Ctrl on Windows and Linux) while dragging turns snapping off, for fine positioning.
   - **Guide lines** in the logo's violet show what an element snapped to, while dragging: across the slide for the slide's edges and centers, between the elements for another element.
   - Works the same in the Edit tab and the Overlays tab (props, themes, screens).
   - The **arrow keys** fine-tune: the selected elements move 2 slide pixels a press, without snapping.
2. **The Reflow editor** — done (ADR-0059); decided with the owner: fix typos and change words without changing how anything looks.
   - Shows **every slide the grid shows** (the playlist or an opened library deck), with each deck's title above its slides, and each slide's number, section label and section color.
   - **Every text box** of a slide is its own field. Typing changes only the text; the box keeps its look.
   - Edits **apply as you type** (a moment after typing stops), so the grid and a live slide follow.
   - **Insert Slide Break** (or ⌘Enter) splits a slide at the cursor into two that look the same. **Backspace** at the very start of any of a slide's fields joins it onto the slide before (in the same deck); text boxes the split copied aren't doubled.
   - **⌘Z** in a field undoes the last change to the slides (typing, a split or a join) and keeps the cursor there, so it can be pressed again and again. Changes made in the Edit tab show in Reflow at once.

*Added by the owner during the phase:*
- Deleting slides, elements and skips takes **⌘Delete** (the **Delete** key on Windows and Linux), so a stray Backspace deletes nothing. Backspace still deletes text.
- **Rotating elements** (ADR-0060):
  - every element but sounds can be turned;
  - drag the handle above it (Shift steps by 15°; it snaps to right angles when close);
  - or type an angle in the inspector;
  - turned elements turn on screen too, videos included.
- **Triangles, stars and hearts** (ADR-0061). The **+ Add Element** menu names its groups, **Content** then **Shapes**, and each entry starts with "Add".
- **The slide's element list** above **+ Add Element** (ADR-0062): every element, front first, in a box that scrolls. A click selects one (⌘/Shift-click for several), and a drag moves it in front of or behind the others. Each row has an **eye**: shut, the element is hidden: drawn nowhere and never played, and it can't be selected or moved (ADR-0063).

**Done when**
- [x] Moving and resizing elements snap to the slide's edges and centers and to other elements' edges and centers, with guide lines, and ⌘ turns it off (tried by the owner on macOS)
- [x] The Reflow tab edits every shown slide's text in place, keeping each box's look, with slide breaks and joins (tried by the owner on macOS)
- [x] Tagged `v0.10.0` (pre-release, tagged by the owner when this phase is merged)

---

## Phase 11 — Macros

**Goal:** Macros and commands the operator can trigger (the **Macros** area of the Show sidebar, a placeholder since Phase 3), including clear and black, which were taken out in Phase 3 to come back as macros.

Props (Phase 8, ADR-0024) are put on screen here: they show over whatever is on screen.

*To be designed with the owner at the start of the phase: what a macro can do, how one is made and triggered (buttons, keys, from slides), and how macros go through the protocol so future remotes can trigger them too.*

**Decided with the owner:** users build their own macros, small "app shortcuts" like Apple Shortcuts, by snapping blocks together as on Scratch (scratch.mit.edu).

*The owner added live inputs, hotkeys, cropping and timers during the phase. **Done**: every step below was built and tried by the owner on macOS (ADR-0064 to ADR-0082).*

**Steps**
1. **The Macros tab** — done (ADR-0064): a new tab between Overlays and Settings (⌘4; Settings is now ⌘5).
   - A dotted grid fills the tab. Drag or scroll to pan; pinch, ⌘-scroll or the +/−/= buttons to zoom.
   - The macro list (left) and the block palette (right) float over the grid, slightly see-through.
   - Sample blocks in Scratch's shapes and colors can be dragged onto the grid, snapped into stacks (hat blocks on top), pulled apart, and dropped on the palette to delete them. Nothing runs or is saved yet.
2. **Saving macros** — done (ADR-0065):
   - **+** adds a macro; right-click to rename, duplicate or delete one (deleting asks first); click one and press Enter to rename it.
   - Each macro's blocks are kept in the library database (schema 17), not yet in `.oplib` exports.
   - The view pans only as far as the blocks, so they never leave it, and an empty macro doesn't pan. The zoom buttons are drawn symbols: zoom in, zoom out, and center on the blocks.
   - Block colors: Events in the app's violet, Slides dark blue, Output dark green, Control dark red.
3. **Selecting blocks** — done (ADR-0066): the right button (a two-finger click) pans; a left-button drag on the grid selects blocks with a box (⌘/Shift-click adds one). Selected blocks move together, ⌘Delete deletes them, and ⌘C / ⌘V / ⌘D copy, paste and duplicate them. Reflow's text is 2.5 times larger.
4. **Symbols and pinned macros** — done (ADR-0067):
   - **+** asks for a new macro's name and symbol (24 drawn icons); right-click → Change Symbol… changes it.
   - Right-click → Pin This Macro shows it in the Show tab's Macros area: a grid of buttons or a list (Settings → Configuration → Macros; grid by default). With none pinned, **Add a Macro** opens the Macros tab.
   - Database schema 18. Pinned macros don't run yet.
5. **Running macros** — done (ADR-0068):
   - Clicking a pinned macro runs it. It lights up violet while it runs and can't be started again until it is done.
   - The blocks: When this macro runs; forward X slides; back X slides; black screen (on display X); clear screen (on display X); Wait X seconds; repeat X times (holding blocks inside it). Each has a tooltip.
   - Values are typed into blocks, and displays chosen from a menu. Control is now Logic.
   - Protocol 24 (black on one display), database schema 19 (old sample blocks cleared).
6. **Props on screen and macro control** — done (ADR-0069):
   - Blocks put props on screen and take them off, on one display or all. Props fade on and off over their own fade time (the new Fade (s) field in the Overlays tab, 0.5 s by default), stay through slide changes, and hide while their display is black.
   - "end macro", "start macro X", and "start macro X and wait for finish": macros started by blocks run on their own, alongside any run from a pinned button.
   - The palette is wider, folds to a strip, and shows its blocks at 80%. Block spacing is even. Protocol 25, database schema 20.
7. **Deck, screen and class blocks** — done (ADR-0070): forward / back X decks; set display X to screen X (remembered); set class X text boxes to Y; hide / show class X elements (on the outputs only, until restart). A new dark purple Screens category; Output is renamed Props. Palette blocks are centered and show tooltips. Protocol 26.
8. **Variables, conditions and if blocks** — done (ADR-0071):
   - Display, prop and screen variables (round, first in their categories) go into "is" / "is not" blocks (pointed) and into matching menus.
   - "is" says what it checks from its sides: a prop on a display or a display set to a screen, "is currently overlaying"; a display and a screen, "is set to"; two of a kind, the same one.
   - "is" blocks go into "if" and "if … else" (Logic). The output engine reports which props are on screen (protocol 27).
   - Palette blocks line up on the left.
9. **Undo on the Macros tab, and what screens hide** — done (ADR-0072): ⌘Z / ⌘⇧Z on the Macros tab (an undo history for each macro). A screen with Hide slide content chooses which kinds of the slide's elements it leaves out (text boxes, shapes, images, videos; Select All), in a box under the checkbox. Database schema 21, protocol 28.

10. **Live video feed, later Live Input** — done (ADR-0073): **+ Add Element → Live Video** puts a camera or capture card on a slide, prop or screen, sized, moved and layered like a video. The LIVE VIDEO section chooses the camera, a sound input (a capture card's sound) and its volume. The operator shows a placeholder with the camera's name; the outputs show the live picture. A camera that isn't plugged in shows nothing. File format 22, protocol 29.
    - **Live Input** (ADR-0076): renamed from Live Video. It starts with no input; CONFIG → Input chooses **Video** (VIDEO: Source, Brightness), **Audio** (AUDIO: Source, Volume; a small microphone icon only the operator sees) or **Display Capture** (DISPLAY CAPTURE: Display, Brightness, Show Pointer; displays OpenPresenter outputs to are marked "(Output)"). File format 23, protocol 30.
    - Settings → Displays: **Rename** gives a display a name of your own (kept by the operator; macros still find it by its label), and the dropdown's "Screen" word is gone. Cameras are asked for the mode that fits the element (the FaceTime camera's default square mode came out squeezed and blurry).
    - **Cropping** (ADR-0077): pictures, videos and live pictures have a CROP section (Top, Bottom, Left, Right in percent) and a crop mode (the Crop button or a double-click), with crop handles and the cut-off part shown faintly. Cropping shrinks the box; the picture stays put. File format 24, protocol 31.
    - Cameras and displays the playlist or a screen uses are kept open (their pictures dropped while off screen), so they appear with their slide (ADR-0078).
    - The editor shows a small preview of the selected Live Input: its camera's or display's picture, or a sine wave as tall as a sound input is loud (ADR-0079, protocol 32). In crop mode, dragging the box moves the crop over the picture.
    - Settings → Audio: a Volume slider for Audio Output and for Audio Monitoring, 100% by default, only quieter (ADR-0080, protocol 33).
    - Audio blocks for macros: set audio output, monitoring or this slide's volume (the slide's lasts until another slide goes live) (ADR-0081, protocol 34).
11. **Hotkeys** — done (ADR-0074): keys that run macros, even while another app is in front (with the `global-hotkey` crate; on Linux Wayland only while OpenPresenter is in front). **Settings → Hotkeys** lists every macro: click its key field and press the keys (Esc cancels; Clear removes it). Any key can be one; a bare key warns "Blocks this key in other apps", and one another app has says "Used by another app". Database schema 22.
    - **Command keys** (ADR-0075): Settings has three parts, Configuration, Connections and **Hotkeys**. Hotkeys has **Commands** (every command's key, starting with the macOS or Windows/Linux defaults; change, clear or reset any, and give keys to menu items without one) and **Macros** (the macro hotkeys above). Keys are matched by the key pressed, so ⌥ combinations work. The + Add Element menu's entries drop their "Add".
12. **Timers in macros** — done (ADR-0082): a dark teal **Timers** category. **create timer NAME (NAME)** names a timer of the macro; its round timer is dragged out as copies. **T count down for LENGTH** / **until TIME** (each also **and keep going**, as overtime), **stop**, **pause**, **resume**, **add LENGTH to timer**, **When timer T ends**, **timer T is done / is running** (for "if"), and **join** for text with a timer. **set class C text boxes to …** takes a timer or a join, and the text boxes count every second (5:09, or 1:05:09). Only the screens that change redraw.

**Done when**
- [x] Macros are built from blocks on the Macros tab, saved in the library, pinned to the Show tab and run from there (steps 1–5)
- [x] Macros put props on screen, change slides, decks, screens and classes, and use variables, conditions and if blocks (steps 6–8)
- [x] Undo works on the Macros tab, and screens choose what Hide slide content hides (step 9)
- [x] A live video feed can be shown: cameras, sound inputs and display capture, with previews and cropping (step 10)
- [x] Hotkeys run macros, and every command's key can be changed (step 11)
- [x] Macros have timers (step 12)
- [x] Tested by hand on macOS (Apple Silicon), by the owner while it was built
- [x] Tagged `v0.11.0` (pre-release, tagged by the owner when this phase is merged)

---

## Phase 12 — First real release

*Numbered Phase 10 until the Phase 5 planning added the Reflow editor and macros; older ADRs still call it Phase 10.*

**Goal:** A build the church can install and use on Sunday.

**Decided with the owner:**
- **Credits** in Settings, below Hotkeys: the main libraries, components and fonts, with links (ADR-0083).
- **macOS:** signed and notarized apps in `.dmg`s, one for Apple Silicon and one for Intel Macs (ADR-0086); the owner has an Apple Developer account.
- **Windows:** an installer `.exe` (Inno Setup), with GStreamer bundled.
- **Linux:** an AppImage, with GStreamer bundled.
- **Releases built by hand** (ADR-0085): the repository stays private until OpenPresenter is finished, so to save Actions minutes the owner builds the three installers with the `packaging/` scripts and attaches them to GitHub releases; the README explains how anyone can build them. CI runs only on pull requests, and not for documentation-only ones.
- Extensive testing by users.

**Moved out by the owner:** the release pipeline in CI (releases are built by hand, ADR-0085), and the user guide and first-launch setup, which become guides on openpresenter.org (the website repository's `features.md`), not part of this phase.

**Built** (being tried by the owner):
- Settings → Credits (ADR-0083).
- Packaging scripts (ADR-0084, ADR-0085, `packaging/README.md`): the `.dmg`, the setup `.exe` and the AppImage, each with only the GStreamer plugins OpenPresenter uses; built by hand, with instructions in the README. Separate Apple Silicon and Intel apps (ADR-0086), a styled disk image (ADR-0087, ADR-0088), macOS 10.15 on Intel (ADR-0089), and the AppImage built in Docker from any computer.
- Log files and local crash logs, with Settings → Configuration → Logging (ADR-0090).
- The database, files and protocol at version 1 (ADR-0091).
- File icons for `.opp`, `.opb`, `.oplib` and `.opd`, and opening them by double-clicking (ADR-0095). Tried in code on macOS; Windows and Linux still need trying.
- Updates (ADR-0092, ADR-0094): Settings → Updates, signed `latest.json` and installers, `packaging/make-update.py`; Update Found with Update Now, or automatic installs at quit. Installing is tried on macOS; Windows and Linux still need trying.

**In scope**
- Packaging: signed + notarized macOS apps (Apple Silicon and Intel), Windows installer, Linux package (AppImage or Flatpak), with GStreamer bundled, and the shared `fonts` folder where both programs find it (ADR-0021). The macOS app says why it uses the camera, microphone and screen recording (`NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, screen capture), for Live Input and its previews (ADR-0073, ADR-0076, ADR-0079)
- The app's name and logo everywhere: the macOS menu bar says "OpenPresenter" (not the program's file name) and the Dock, the window and the Windows/Linux taskbar show `logo.svg` (deferred here from Phase 5 by the owner: it comes with the app bundle)
- Local crash logs
- File icons and opening OpenPresenter's own files from the system (added by the owner, ADR-0095)
- Updates (moved here from Future by the owner): opt-in checks for a newer version, signed by the developer, then downloading and installing it (ADR-0092)
- A real Sunday service run on OpenPresenter
- **A clean database for 1.0** (the owner's decision): delete every database upgrade step written during the pre-releases (`crates/database`, `migrate` and the `upgrade_to_version_*` steps and their tests) and make the current schema **version 1**, created in one step. Databases from the alpha pre-releases aren't upgraded: they may be refused or have their data wiped, which is fine before 1.0. From 1.0 on, every schema change gets an upgrade step that keeps the user's data.
- **Clean file formats and protocol for 1.0** (the owner's decision), for the same reason: less code to ship. `.opp`, `.opd` and `.oplib` files go back to **format version 1**, and the protocol between the two apps to **version 1**. Remove the old-version fixtures and anything kept only for pre-release versions, and write a new set of version-1 fixtures. Files saved by the alpha pre-releases won't open in 1.0, which is fine. From 1.0 on, files saved by any released version keep opening.

**Done when**
- [ ] Public release testing done (see **Releases and testing**, and the checklist in [`user_testing.md`](user_testing.md)): every supported platform by hand, all budgets met on the reference hardware, and the church iMac Pro with its real projector
- [x] The database starts again at schema version 1, with no pre-release upgrade steps left *(ADR-0091; a pre-release database is renamed aside at startup)*
- [x] `.opp`/`.opd`/`.oplib` files and the protocol start again at version 1, with only version-1 fixtures *(ADR-0091)*
- [ ] A volunteer installs and runs a service with no developer help
- [ ] Settings → Credits lists what OpenPresenter is built with (ADR-0083)
- [ ] The README explains how to build the macOS, Windows and Linux installers, and a release has all three attached
- [ ] Tagged `v1.0.0`

---

## After 1.0 (not scheduled)

Picked one at a time, each becoming its own phase with the same structure: network remote, stage display, NDI output, messages and timers, scripture, lighting/MIDI/OSC triggers, web editing companion. See `features.md` → **Future**.
