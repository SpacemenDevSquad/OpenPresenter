# Changelog

All notable changes to OpenPresenter are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/). Each phase in [`development_plan.md`](development_plan.md) ends with a release.

## [Unreleased]

### Added — Phase 12: First real release (in progress)
- **Downloads for macOS, Windows and Linux** (ADR-0084): a `.dmg` for Apple Silicon Macs and one for Intel Macs (ADR-0086), signed and notarized when built with an Apple Developer certificate, with their own violet drive icon and a background showing where to drag the app (ADR-0087, ADR-0088); a Windows setup `.exe`; and a Linux AppImage, which can also be built in Docker from any computer. Each carries only the GStreamer it uses, and `packaging/README.md` explains how to build them (ADR-0085).
- **Settings → Credits** (ADR-0083): the libraries, components and fonts OpenPresenter is built with, what each is for, its license, and a link to its home page.
- **Log files and crash logs** (ADR-0090), kept on the computer and never uploaded: the last 10 launches, a crash file when OpenPresenter crashes, a notice at the next start, and Settings → Configuration → Logging to see their size, open or purge them, and turn on detailed logs.
- **Updates** (ADR-0092, ADR-0094), off until turned on in Settings → Configuration → Updates: OpenPresenter asks openpresenter.org for the newest version and believes the answer, and the download, only if they are signed with the developer's key. **Update Found** offers Update Now (download, quit, install, reopen), Release Notes and Ignore; with **Automatically install updates** on, updates download quietly and install when OpenPresenter quits, and the next start says so.
- **File icons and double-clicking** (ADR-0095): playlists, bundles, libraries and decks have their own icons, and open in OpenPresenter when double-clicked (on Linux, with an AppImage integration tool). If OpenPresenter is running, it opens them itself. Dropping a library file on the window imports it.
- **The app's icon on Windows and Linux** (ADR-0096): in the window, the taskbar, and inside the Windows programs and setup.
- **New Deck in the library**: the Library tab's + makes an empty "Untitled" deck, in the category being viewed, and opens it.
- **Verifying a download**: each release has a `SHA256SUMS.txt`, and the README explains how to check a download with it.

### Changed
- **Version 1.0.0**, and version 1 of the database, the `.opp`/`.opd`/`.oplib`/`.opb` files and the protocol (ADR-0091). Files and libraries from the pre-releases aren't read: a pre-release library database is renamed aside at startup, and OpenPresenter starts with an empty library.
- The Intel Mac app runs on **macOS 10.15 Catalina** and later; the Apple Silicon app on macOS 11 and later (ADR-0089).
- **Releases are built on GitHub** (ADR-0097): a version tag builds the four installers, and once the owner approves, makes `SHA256SUMS.txt` and the signed update file and drafts the release.
- CI runs only on pull requests, and not when one changes only documentation (ADR-0085).
- The output engine writes its own log, in the logs folder, instead of `openpresenter-output.log` in the temporary folder.
- The app reports the version its installer was built as, given to the packaging scripts, rather than `Cargo.toml`'s (ADR-0093). `packaging/README.md` is reorganized: publishing releases, updates, then building and signing for each system.

### Fixed
- **Selecting text in the slide editor**: every second click, and most drags, were lost while typing in a text box. A double-click now selects its word the first time, also when it starts the typing, and a third click selects the line.
- A slightly shaky double-click no longer nudges the text box: an element moves once the mouse has gone a few points.

## [0.11.0] — 2026-11-27 — Phase 11: Macros (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

**Size** (macOS Apple Silicon, release build): the operator is 31.8 MB (29.2 MB in 0.10.0) and the output engine 11.8 MB (11.7 MB). Kept-open live inputs drop their pictures while off screen, and a screen showing a timer redraws only itself, once a second.

### Added
- **The Macros tab** (⌘4; Settings is now ⌘5, ADR-0064): a dotted grid to build macros on, from blocks snapped together as in Scratch. Drag or scroll to pan, and pinch, ⌘-scroll or the round buttons in the corner to zoom or center on the blocks; the view never pans away from them. The macro list and the block palette float over its edges.
- **Macros are saved** (ADR-0065): + adds one; right-click to rename, duplicate or delete it, or press Enter to rename the selected one. Each keeps its blocks in the library database (schema 17). The blocks don't run yet.
- **Selecting blocks** (ADR-0066): drag a box on the Macros grid to select blocks (⌘/Shift-click adds one); move them together, delete them with ⌘Delete, or copy, paste and duplicate them. Pan with the right button (a two-finger click on a trackpad).
- **Macro symbols and pinning** (ADR-0067): a new macro is given a name and one of 24 symbols (right-click → Change Symbol… later). Right-click → Pin This Macro shows it in the Show tab's Macros area, as a grid of buttons or a list (Settings → Configuration → Macros). With nothing pinned, the area offers **Add a Macro**. Database schema 18.
- **Macros run** (ADR-0068): click a pinned macro to run it; it lights up violet until it is done and can't be started twice. Blocks: **When this macro runs**, **forward / back X slides**, **black screen** and **clear screen** (on every display or one), **wait X seconds** and **repeat X times**, with values typed in and a tooltip on each. Protocol 24 and database schema 19 (blocks saved with the old sample blocks are cleared).
- **Props on screen** (ADR-0069): blocks overlay a prop on one display or all, and remove one prop or all of them. Props fade on and off over their own fade time (**Fade (s)** in the Overlays tab, 0.5 s by default), stay through slide changes, and hide while their display is black. Protocol 25 and database schema 20.
- **end macro**, **start macro X** and **start macro X and wait for finish** (ADR-0069). A macro started by a block runs on its own, alongside any run from its pinned button.
- The block palette is wider, folds to a strip, and shows its blocks at 80%.
- **forward / back X decks**, **set display X to screen X**, **set class X text boxes to Y** and **hide / show class X elements** (ADR-0070), in a new **Screens** category. **Output** is renamed **Props**. Protocol 26.
- **Variables, conditions and if blocks** (ADR-0071): display, prop and screen variables go into **is** / **is not** blocks (which say what they check, such as "is currently overlaying" or "is set to") and into matching menus; "is" blocks go into **if** and **if … else**. The output engine reports which props are on screen (protocol 27).
- Palette blocks line up on the left, so their notches line up.
- **Undo and redo on the Macros tab** (ADR-0072): ⌘Z, ⌘⇧Z and ⌘Y, for each macro.
- **Screens choose what Hide slide content hides** (ADR-0072): text boxes, shapes, images and videos, or all of them. Database schema 21, protocol 28.
- **Live Video** (ADR-0073): **+ Add Element → Live Video** puts a camera or capture card on a slide, prop or screen, sized, moved and layered like a video. Its **LIVE VIDEO** section chooses the camera and, optionally, a sound input (a capture card's sound) with a volume. The operator shows a placeholder with the camera's name; the outputs show the live picture while its slide is live. A camera that isn't plugged in shows nothing. File format 22, protocol 29.
- **Live Input** (ADR-0076) replaces Live Video: **+ Add Element → Live Input** starts with no input, and **CONFIG → Input** chooses **Video** (a camera or capture card, with Brightness), **Audio** (a sound input with Volume, shown as a small microphone icon only the operator sees) or **Display Capture** (one of the computer's displays, with Brightness and **Show Pointer**; displays OpenPresenter outputs to are marked "(Output)"). File format 23, protocol 30.
- **Cropping** (ADR-0077): pictures, videos and live pictures can be cropped, in the **CROP** section (Top, Bottom, Left and Right, in percent) or in crop mode (**Crop**, or double-click the element): drag the dark handles, or drag the box to move the crop over the picture (never past its edges); the part cut off shows faintly around it. The box shrinks with the crop and the picture stays where it was. Esc or **Done** ends crop mode. File format 24, protocol 31.
- **Live Input previews** (ADR-0079): the VIDEO and DISPLAY CAPTURE sections show a small live picture of the chosen source, and AUDIO a line that is flat in silence and grows into a taller, tighter wave the louder the sound input is, to check the right one is chosen. Protocol 32.
- **Settings → Audio** has a **Volume** slider for Audio Output and for Audio Monitoring (ADR-0080): 100% (the default) is normal volume, and they only make things quieter. Protocol 33.
- **Audio blocks** for macros (ADR-0081), in a new dark yellow **Audio** category: **set audio output volume to X %** and **set monitoring volume to X %** (kept, as the Settings sliders), and **set this slide's volume to X %** (the live slide's sound until another slide goes live; never saved). Protocol 34.
- **Timers** (ADR-0082), in a new dark teal **Timers** category: **create timer** names one (drag its timer out to use it), **count down for 5:00** or **count down until 11:00 AM** (each also **and keep going**, past zero as -0:05), **stop / pause / resume timer**, **add 1:00 to timer**, **When timer T ends**, **timer T is done / is running** for "if" blocks, and **join** for text and timers together. **set class C text boxes to** takes a timer or a join, so a screen can show "Service starts in 5:09", counting every second.
- Display Capture lists displays by their own names, not the names given in Settings.
- The sound preview's wave follows the input's Volume.
- **Hotkeys** (ADR-0074): **Settings → Hotkeys** gives any macro a key that runs it, even while another app is in front (on Linux under Wayland, only while OpenPresenter is in front). Click the key field and press the keys; Esc cancels. A key without ⌘, ⌃ or ⌥ warns that it blocks that key in other apps. New dependency: `global-hotkey`. Database schema 22.
- **Command keys** (ADR-0075): Settings now has **Configuration**, **Connections** and **Hotkeys**. **Hotkeys → Commands** lists every command (File, Edit, View, Window, Show, Editor, Text, Reflow) with its key: the macOS or Windows/Linux default to start, changed by clicking its field and pressing the keys, with **Clear** and **Default**. Menu items without a key can be given one. **Hotkeys → Macros** has the macro hotkeys.

### Fixed
- A screen's class text changing redrew every display; now only the screens it changed redraw.
- A selected macro block (and an "if" condition slot something hovers over) was drawn a little smaller and shifted off its place.
- Dragging a live sound input's icon showed it squeezed.
- A camera appeared about a second after the rest of its slide: cameras and displays the playlist uses are now kept open, and appear with the slide (ADR-0078).
- Cameras showed a squeezed, blurry picture (the FaceTime camera's default square mode, with a broken pixel shape): a camera is now asked for the mode that fits its element.
- Words in macro blocks were spaced unevenly and could touch the block's edge.

### Changed
- Reflow's text is 2.5 times larger.
- **Settings → Displays**: each display has **Rename**, to give it a name of your own (shown in the live preview, macro blocks and display capture; macros and screens still find it by its own label). The "Screen" word before its dropdown is gone.
- The **+ Add Element** menu's entries drop their "Add" (Text Box, Image, …).
- **Redo** is ⌘⇧Z on a Mac and Ctrl+Y on Windows and Linux; ⌘Y and Ctrl+Shift+Z no longer redo unless given to Redo (ADR-0075).

## [0.10.0] — 2026-11-26 — Phase 10: Reflow editor and snapping (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

**Size** (macOS Apple Silicon, release build): the operator is 29.2 MB (28.8 MB in 0.9.0) and the output engine 11.7 MB (unchanged). A turned element costs one extra image only when its slide is drawn, and a turned video is turned by the GPU as it is shown, so frame rates are unchanged.

### Added
- **Snapping in the slide editor** (ADR-0058): moving elements snaps their edges and centers to the slide's edges and center lines and to other elements' edges and centers; resizing snaps the dragged edges. Violet guide lines show what they snapped to. Hold ⌘ (Ctrl on Windows and Linux) while dragging to move freely. The **arrow keys** move the selected elements 2 pixels at a time.
- **The Reflow editor** (ADR-0059), the sidebar's **Reflow** tab: every slide the grid shows, as plain text, one field per text box, under each deck's title and each slide's number, section label and section color. Fix typos and change words without changing how anything looks; edits apply a moment after you stop typing. **Insert Slide Break** (or ⌘Enter) splits a slide at the cursor; **Backspace** at the start of a slide's field joins it onto the one before. ⌘Z undoes, again and again, without leaving the field.
- **Rotate elements** (ADR-0060): every element but sounds can be turned with the handle above it (Shift for 15° steps; it snaps to right angles when close) or the **Angle** field. Turned elements are turned on every display, videos and animated GIFs included.
- **Triangles, stars and hearts** (ADR-0061), with a fill and an outline like circles.
- **The slide's element list** (ADR-0062) above **+ Add Element**: every element, front first. Click to select one (⌘/Shift-click for several), even when it is hidden behind others; drag a row to move it in front of or behind the others.
- **Hide elements** (ADR-0063) with the eye in the element list: a hidden element is drawn on no display or preview, never plays, and can't be selected or moved.
- **⌘A** selects all the text while typing in a text box.

### Changed
- **Deleting takes ⌘Delete** (the **Delete** key on Windows and Linux): slides, elements and skips. A stray Backspace deletes nothing; Backspace still deletes text.
- The **+ Add Element** menu says "Add …" on every entry and lists **Content** before **Shapes**, each under its name.
- **+ Add to presentation** on a library deck you opened now goes back to the playlist, scrolled to the deck just added.
- **`.opp`/`.oplib`/`.opd` format 21, protocol version 23** (rotation, shapes, hidden elements). Older files aren't converted before 1.0; the library is kept.

### Fixed
- **Disable** in the Edit tab's slide menu did nothing.
- An element's resize handles couldn't be grabbed where an element in front of it covered them.
- Media tests failed on Windows (paths with backslashes).

## [0.9.0] — 2026-11-25 — Phase 9: Video, audio and autosaving (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built, with their own videos (including a 1080p 60 fps one), an animated GIF, an MP3, an AirPlay TV as a sound device and an external drive. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

**Performance** (macOS Apple Silicon M1 Pro, release build, output on a 4112 × 2658 display at 120 Hz, ADR-0053, ADR-0054): one H.264 video uses about 0.2 of a processor core; 25 videos on one slide about 1.3 cores and 790 MB, all smooth; 25 copies of an animated GIF about 0.25 of a core and 276 MB; 12 videos and 13 GIFs together about 0.95 of a core. Frames draw in about 0.2 ms, and the display kept above 100 frames per second in every case. A 1080p 60 fps video showed 60 frames per second on the overlay. The operator is 28.8 MB (27.7 MB in 0.8.0) and the output engine 11.7 MB, plus GStreamer (installed separately for now).

### Added
- **Videos on slides** (ADR-0037): + Add Element → Video (or drop a video on the Edit tab) adds a video. It is copied once into OpenPresenter's **media folder** (named by a fingerprint) and plays on the output with **GStreamer**, between the slide's other elements (lyrics over a motion background), with its sound. The editor, thumbnails and preview show its poster, and the output a message when the file is missing.
- **Videos play while they convert** (ADR-0039): an added video goes on its slide at once and plays from a temporary copy while it converts; when it is done, the copy is deleted and the slide plays the converted video. A video that can't play shows a message in its place (wait for it to finish converting, or turn conversion on). **Settings → Video** can turn conversion off (videos are then kept as they are).
- **Videos are stored as H.264 MP4** (ADR-0038): H.264 videos are rewritten into MP4 without metadata; others are converted with the computer's own encoder, shrunk to 4K. They convert one at a time in the background while you keep working, with a **progress bar** beside the output's status (hover for details). Adding the same video again doesn't convert it twice.
- **Output status:** a green dot and "Output connected" while the output shows on a display; a red dot and "Output disconnected" when it shows on none.
- **The video folder** (ADR-0040): videos are never deleted on their own (a saved playlist may still use one); **Settings → Video** shows the folder's size, opens it and purges it. After a crash, leftovers are tidied away at startup and unfinished conversions start again. A live video keeps playing its original copy until its slide leaves the screen; the converted video is used from then on.
- **Settings → Debug:** show the output's frame times (draw time and frames per second) on every display, also while a video plays.
- **Loop** for videos: makes them start again at their end, for motion backgrounds; it takes effect on a live video at once.
- **Brightness** for videos (ADR-0041): a slider in the editor's VIDEO section; 50% is as recorded, lower is darker, higher is brighter (for dim projectors).
- A video whose file is gone says **"Video File Missing"**; a video that can't play shows a gray box in its shape behind the message.
- **Playback** for videos (ADR-0042, ADR-0043): VIDEO → Playback… opens a window that plays the video with a timebar, only between its start and end bars; drag the bars or type the times, tick Loop, then Done. The video plays (and loops) only between them.
- **Skip sections** (ADR-0044): Add Skip in the Playback window leaves a part of the video out (drag its red bars or type its times; Remove Skip or Delete). The output jumps over it seamlessly.
- The editor shows a video's **poster** (its picture 1 second in, with a play sign) instead of a gray box, and its **file name** above Playback….
- **Settings → Audio** (ADR-0046): **Audio Output** chooses the sound device slides play through (a playing video moves there at once) and **Audio Monitoring** the one the Playback window plays through. A chosen device that isn't plugged in plays nothing until it is, and is used again within 2 seconds of coming back (ADR-0047).
- **Drop files into a slide** (ADR-0057): drag pictures, videos or sounds from Finder or Explorer onto a slide in the Show tab. Pictures and videos fill it as far as they can without changing shape; a sound's icon goes to its top-right corner. While files hover, the slide they would go into is highlighted. On Linux they go into the selected slide.
- **Sounds on slides** (ADR-0055): + Add Element → Audio (or drop an audio file) puts a small speaker icon on the slide, shown only to the operator. The sound is converted to AAC (`.m4a`) in the background, plays through Audio Output while its slide is live, and has the same Playback window as videos (trim, skips, Loop, volume). Sounds are kept like pictures (ADR-0056): saved inside `.opp`, `.opd` and `.oplib` files, and deleted when nothing uses them.
- **Animated GIFs play** on the output (ADR-0054), any number on a slide along with videos; copies of one GIF share one player.
- **Any number of videos on one slide** (ADR-0053), each made at the size it is shown; 25 at once on a 4K display took about 1.3 processor cores on an M1 Pro. A display connected while a video slide is live now plays its videos.
- **Playlist bundles** (ADR-0052): **File → Export Playlist → OpenPresenter Bundle (.opb)** packs the playlist with its pictures and videos, to take a service to another computer. **File → Import Playlist → OpenPresenter Bundle** opens one as a new playlist (save it as `.opp` to keep it) and copies its videos into the video folder. A playlist without videos is pointed to Save As .opp instead.
- **File → Open Recent** (ADR-0051) lists the last 10 playlists opened or saved; the playlist open when OpenPresenter quit opens again when it starts.
- **Library files carry their videos** (ADR-0050): exporting a library packs the videos its decks use into the `.oplib` (as they are; the rest stays Brotli-compressed), and importing copies them back into the video folder, in the background.
- **Autosave** (ADR-0049): Settings → Saving saves the open playlist to its file every 15 seconds (on by default; the time can be changed), in the background. Playlists never saved, or on a drive that isn't connected, aren't autosaved.
- **Set max imported video resolution** (ADR-0048) in Settings → Video: videos added from then on are converted down to 1440p, 1080p, 720p or 480p if larger, for older computers.
- **Settings** has two categories (ADR-0047): **Configuration**, one page to scroll through, with its sections (Library, Deck, Saving, Video, Audio, Debug) in the sidebar to jump to; and **Connections**, with Displays.
- **Volume** for videos (ADR-0045): a slider in the Playback window; 50% is as recorded, 0% silent, 100% twice as loud. It takes effect on a live video at once.

### Fixed
- Video slides were drawn darker than the video (the debug overlay's dark box was drawn behind them).

### Changed
- **`.opp`/`.oplib`/`.opd` format 18, protocol version 20, database schema 16** (videos).
- Developers need **GStreamer** installed (see the README); CI installs it on every OS.

## [0.8.0] — 2026-11-24 — Phase 8: Images, props, themes, PowerPoint and screens (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built, with their own pictures, a real SongSelect download and their own PowerPoint (through both PowerPoint and LibreOffice). CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

**Performance** (macOS Apple Silicon, release build): a slide filled by a 4K photo takes 190 ms to draw the first time (decoding the picture) and 79 ms after that, on the output's background drawing thread, which prepares the live, next and previous slides ahead of time; crossfades only blend finished images, so frame rates are unchanged. The operator is 27.7 MB (21.5 MB in 0.7.0: picture decoding and PDF drawing) and the output engine 11.4 MB.

### Added
- **Pictures on slides** (ADR-0023): + Add Element → Image adds a picture (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, SVG; HEIC on macOS). Pictures are stored as WebP (lossy quality 85, or lossless when smaller), animated GIF (shown still until Phase 9) or SVG, without metadata, and shrunk to fit 4K. They travel inside `.opp`, `.opd` and `.oplib` files and live in the library database only while something uses them.

- **Overlays tab** (ADR-0024, ADR-0025), between Edit and Settings (⌘3), laid out like the Edit tab. Its left sidebar has Props, Themes and Screens.
  - **Props** are ready-made overlays such as a logo or a lower third. **Themes** set how imported songs look. **Screens** give each display its own look (below).
  - **+** adds one: a single slide edited with the same editor and toolbar as the Edit tab, with a Name and an Aspect ratio in place of the deck settings. Right-click to delete.
  - Both are kept in the library database. Putting props on screen comes with the Macros phase.
- **Screens** (ADR-0034, ADR-0035): the Overlays tab's Screens list (made like themes), and a **Screen** dropdown on each display in Settings → Displays (Default, or a screen). A display with a screen shows the live slide with the screen's elements on top, or with **Hide slide content** only the screen's elements (for example the lyrics alone on a rear projector for the band). A screen's text box can show all the text of the **current, previous or next slide** (Config → Content), a screen can **override the fade time** for its displays (ADR-0036), and each element of a screen can have a **class** name (for macros later). The Show tab's preview shows the display's screen.
- **PowerPoint import** (ADR-0030): File → Import to Library → PowerPoint… (or drop `.pptx`/`.ppt` files) turns each slide into a picture and the file into a library deck. Microsoft PowerPoint or LibreOffice must be installed to draw the slides; without either, a message offers links to both. New dependency: `hayro` (draws the slides' PDF pages). **Settings → Deck → Drawn by** chooses PowerPoint or LibreOffice; only an installed app can be chosen (choosing one that isn't offers a link to install it), and with neither it says "No target" (ADR-0031, ADR-0033). While it converts, an **Importing…** window with a spinner and **Cancel** shows (ADR-0032).
- **Apply Theme…** (ADR-0029): right-click a slide (or the selected slides) in the Show tab to give them a theme's look, with a preview and a warning that everything but the text is removed. Undo brings them back.
- **⌘A / Ctrl+A** (ADR-0029): selects every slide in the Show tab (playlist or open deck), or every element on the slide in the editor.
- **Autosize Min and Max** (ADR-0028): with Autosize on, a text box can have a smallest and largest size (empty is no limit). Text never goes below Min, even if it then overflows.
- **Copy, Paste and Duplicate props and themes** from their right-click menu (ADR-0028); a copy goes to the end of its list, named `Name [1]`. Props and themes stay separate: a prop pastes only into Props, a theme only into Themes.
- **Importing songs with a theme** (ADR-0026, ADR-0027): a theme's text box has a **Config** section, **Receive text input from import**, with how many **Lines** it holds (one box per theme). Such a box shows "Text" once per line and can't be typed into. When `.txt` songs are imported and a theme has such a box, a dialog offers the themes in a dropdown (or No theme, the usual way), with a preview of a middle slide in the chosen theme. Each slide then copies the theme, with the song's lines in that box in its style.
- **Circles:** + Add Element → Circle adds a circle (stretch it into an oval) with the same fill and outline settings as a rectangle. The Add Element menu lists shapes (Rectangle, Circle), then content (Text Box, Image).
- **Size fields:** with pictures or shapes selected, the toolbar's Size section has Width and Height and a small lock beside its title (on by default) that keeps each one's shape when one side is typed or stepped, and when it is resized with its handles (as if Shift were held). The fields follow along while a handle is dragged.
- **Smoother editing:** a dragged element moves with the mouse without redrawing the slide (no more lag behind its frame). **Shift** while resizing keeps an element's shape. **Pictures dropped** on the Edit tab go onto the slide. An unsupported dropped file just says "Unsupported file type".

### Fixed
- PowerPoint imports through Microsoft PowerPoint on macOS failed with "Operation not permitted" when run from the app: it now works in OpenPresenter's own temporary folder (ADR-0032).
- Pasting or duplicating a theme's import box no longer makes a second one: the copy becomes an ordinary text box.
- With the Size lock on, stepping a wide rectangle's width now changes its height too (each step rounded from the last, so the height never moved).

### Changed
- **Settings → Deck no longer has "Lines per slide"** (ADR-0027): the import theme's text box decides it; imports with no theme get 2 lines per slide.
- **`.opp`/`.oplib`/`.opd` format 10, protocol version 11, database schema 12** (pictures, then circles, props, themes, theme import boxes, Autosize limits and screens). Older files aren't converted before 1.0; the library is upgraded in place.
- Phase 8 is re-planned by the owner: images, props (overlays), import themes, PowerPoint import, and per-screen looks.

## [0.7.0] — 2026-11-24 — Phase 7: Text import (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) with a real SongSelect download. CI builds and tests on macOS, Windows and Linux.

### Added
- **Song-aware text import** (ADR-0022): song lyrics such as a CCLI SongSelect download become a titled deck with labeled, colored sections (Verse 1, Chorus…) split into slides, the authors, copyright and CCLI number filled in, and a Title slide. Other text imports as before.
- **Settings → Deck:** "Lines per slide" (1–8, default 2) and "Start songs with a Title slide" (on by default) for text imports.

### Changed
- The font picker reads the bundled fonts from the shared fonts folder instead of a second copy built into the operator (ADR-0021 update): the operator is 21.5 MB, the whole app about 40 MB on Apple Silicon.

### Removed
- File → Import to Library → SongSelect… (coming soon): SongSelect's lyrics download is a text file, which the text import handles.

## [0.6.0] — 2026-11-24 — Phase 6: ProPresenter import (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built, with real ProPresenter files. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

### Added
- **ProPresenter import** (ADR-0016, ADR-0017):
  - **Library:** File → Import to Library → ProPresenter Library Folder… / ProPresenter Songs….
  - **Playlists:** File → Import Playlist → ProPresenter Playlist… opens a `.proplaylist` in place of the open playlist, with headers as dividers.
  - **What comes over:** each slide's text with its layout and styling (positions, fonts, sizes, colors, ALL CAPS, backgrounds and outlines, parts styled differently), groups as colored slide labels, the arrangement's order, author/copyright/CCLI number, and disabled slides.
  - **Decks** take ProPresenter's slide shape.
  - **Not imported, and listed:** media, shadows, letter outlines and line spacing.
- **Every imported label has a color:** a group without one takes the color of a same-named group in the song or import, else violet, blue, red and green in turn, never matching the section next to it.
- **Drop files on the window** (ADR-0016): ProPresenter songs and folders, `.proplaylist`, `.opp`, `.opd` and `.txt` files are each handled as their menu item would.
- **Deck files (`.opd`)** (ADR-0020): right-click a library deck → Export…; File → Import to Library → OpenPresenter Deck…, or drop them on the window.
- **Song details** on decks (author, copyright, CCLI number), in the editor's Deck tab.
- **Styled text** (ADR-0017, ADR-0018):
  - **Mixed styles:** a text box can mix sizes, fonts, weights and colors.
  - **Typing:** you type on the text as it will look on screen, with a drawn caret and selection.
  - **Selecting:** drag or Shift-click; a double-click selects a word, a triple-click a line.
  - **Styling the selection:** the toolbar's font, size, weight, I/U/S and color change only the selected characters, and ⌘B/⌘I/⌘U toggle bold, italic and underline.
  - **"Multiple":** fields say so where the selection mixes styles.
- **Vertical alignment** (Top / Middle / Bottom) in the editor's Layout section.
- **Disabled slides** (ADR-0019): right-click → Disable Slide(s) / Enable Slide(s). They are dimmed with a crossed-out eye, can't go live, and Next/Previous skip them.
- **Number fields:** Size, outline Width, Corners and Fade apply typed values on Enter or when the field is left, have up/down arrows (Fade steps by 0.1 s), and say "Multiple" when the selected elements differ.

### Changed
- **`.opp`/`.oplib` format 5, protocol version 5 and database schema 6** (song details, styled parts, vertical alignment, disabled slides). Older files aren't converted before 1.0; the library is upgraded in place.
- **App size:** the bundled fonts are one folder shared by both programs (ADR-0021), and release builds strip symbol names. The app is about 50 MB installed on Apple Silicon (it was about 65 MB).
- A whole box's font size makes all of its text that size, as the other toolbar settings do.

## [0.5.0] — 2026-11-23 — Phase 5: Polishing and UX Design (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built, including a keyboard-only run-through of a service. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

### Added
- **Reorder slides by dragging,** in the Show grid and the editor's slide list: within a deck, or into another deck (scaled to its aspect ratio, as when pasting). In the Show grid, dragging a selected slide moves the whole selection. A bar shows where they will land, the list scrolls near its edges, a drag never puts a slide live, and the live slide keeps showing. Undo puts them back.
- **Menu bar:** File → Import to Library ▸ Text File… (SongSelect… and PowerPoint… shown as coming soon); Edit → Cut, and every Edit item works in the Show tab too; a **Window** menu with Minimize, Zoom and Enter Full Screen, which on macOS also has Fill, Center, Move & Resize, Full Screen Tile and moving to another display (ADR-0014).
- **Cut** (⌘X) for slides and elements.
- **The Show grid follows the live slide:** stepping with the arrow keys (or Space, Page Up/Down) scrolls the live deck to the top, and in a deck taller than the window, keeps scrolling so the live slide stays in view. Clicking a slide doesn't scroll.
- **Tooltips** on the editor's symbol-only buttons: Italic, Underline, Strikethrough, the four alignments, the color swatches (Pick a Color), Add Slide and the layer buttons.
- **Slide labels and colors (sections):** right-click slides → Set Label… / Remove Label, or the Slide Label field at the top of the editor's Slide tab. A section's slides get a colored strip; the first shows the label. Operator window only; kept in library decks (ADR-0015).

### Changed
- The editor's Slide toolbar is organized into Layer, Font, Layout, Background and Outline sections with dividers, evenly sized controls and more room; the font is a searchable dropdown; color fields open the color wheel from their swatch.
- The editor's **Layer** buttons are icons (Bring to Front, Bring Forward, Send Backward, Send to Back) in one row, instead of four word buttons.
- File → Import Text to Library… is now File → Import to Library → Text File…
- **`.opp`/`.oplib` format 3 and protocol version 3** (for slide labels). Playlists saved by v0.4.0 aren't converted before 1.0; the library is kept.

### Fixed
- **Justify** now stretches every line to both edges, the last one and lyric lines (typed with Enter) too, not only lines that wrap; underlines and strikethroughs stretch with them.
- Choosing a **weight a font doesn't have** (such as Semibold in Comic Sans) no longer makes the text fall back to the default font: those weights are grayed out, and changing the font moves the text to the nearest weight it has.
- The editor's toolbar no longer scrolls sideways; every control lines up.

## [0.4.0] — 2026-11-23 — Phase 4: Library & editor (pre-release)

Tried by hand by the owner on macOS Apple Silicon (M1 Pro) while it was built. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

### Added

*Part 2: the slide editor*
- **The Edit tab:** the slides of the presentation (or of an opened library deck) on the left, the slide in the center and a toolbar on the right. **Add Element** adds text boxes and rectangles, which can be typed into (text), moved, resized, restyled, put in front of or behind each other, and deleted; changes to a library deck are saved to the library (ADR-0009, ADR-0010).
- **Text boxes:** font, size or **Autosize** (fill the box), color, weight, italic, underline, strikethrough and alignment (left, center, right, justify), with word-processor alignment icons.
- **Rectangles:** fill, outline width, solid/dashed/dotted outline, outline color and corner radius.
- **Colors** with opacity: a hex box (`#RRGGBB` or `#RRGGBBAA`, applied as you type) and a color wheel with brightness and opacity sliders.
- **Fonts:** 11 bundled OFL families (Noto Sans, Noto Serif, Montserrat, Open Sans, Source Sans 3, Raleway, Oswald, Bebas Neue, Playfair Display, Lora, Bitter) plus the computer's own fonts, loaded only when needed. A missing font shows in Noto Sans, and the editor says so.
- **Slide sizes:** 16:9, 16:10 or 4:3 per presentation; other screen shapes show black bars.
- **⋯ menu** on each presentation item: Rename, Add to Library, Remove from Presentation (replaces the +).
- **Undo and redo** (⌘Z / ⌘⇧Z) of every change to the playlist or the opened library deck.
- **Copy, paste, duplicate and delete** elements and slides (⌘C / ⌘V / ⌘D / Delete in the Edit tab; right-click a slide in the Show grid), and **add blank slides**.
- **Sidebar tabs:** Library, **Playlist** (every deck and divider in order; a click scrolls to it without changing the live slide; + adds a new deck or divider after the selected one) and Reflow (coming soon).
- **Dividers:** colored full-width bars with large text that split a playlist into sections; rename them or change their color from their ⋯ menu.
- An **Edit** menu (Undo, Redo, Copy, Paste, Duplicate, Delete).
- **Select several slides** in the Show grid (Shift-click a range, ⌘-click single slides; a plain click only goes live) and copy, paste, duplicate or delete them with ⌘C / ⌘V / ⌘D / Delete or the right-click menu.
- **Duplicate decks** in the Playlist tab and the library (right-click → Duplicate): the copy is called "Title [1]", then [2], [3], …
- **Playlist tab:** right-click a deck or divider to rename, recolor, add to the library or delete it; Enter renames the selected entry in place; drag entries to reorder the playlist (the live slide keeps showing).
- Tabs (Show / Edit / Settings and Library / Playlist / Reflow) sit on a gradient line, the selected tab joined to it.
- **Each deck has its own aspect ratio and fade time** (the editor's new **Deck** tab), and **Settings → Deck** sets the defaults new decks start with (ADR-0013).
- Text boxes: **All caps**, and a **background and outline** like rectangles.
- **Select several elements** (⌘-click or drag a box) to move them together and change their common settings at once.
- ADR-0009, ADR-0010, ADR-0011.

*Part 1: the library*
- **One local SQLite database** (`openpresenter.db`) for the library, categories, the display setup and user settings, opened by both apps (ADR-0008).
- **The library:** a collapsible sidebar on the Show tab with search as you type over titles and lyrics and a category filter (All, then each category). A click opens a deck; right-click adds it to the presentation, renames it, changes its category or deletes it.
- **Adding decks:** File → Import Text to Library…, and a + on each presentation item. Adding asks for a category; a title already in the library asks Overwrite / Keep both / Skip (with "do this for all").
- **Settings → Library:** categories (add, rename, delete), Clear library (after "Are you sure?"), and export/import of whole libraries as `.oplib` files.
- Settings → Displays shows an added display that isn't plugged in in red, with **[DISCONNECTED]**.
- ADR-0008.

### Changed
- **Songs are now called decks** everywhere (ADR-0012); a deck is any group of slides (a song, sermon notes, later videos).
- **Protocol version 2, `.opp`/`.oplib` format 2, database schema 5.** Files from v0.3.0 and earlier test builds aren't converted (before 1.0 old files aren't kept); opening the new version empties the library's decks from earlier test builds.
- The release binaries are bigger because of the fonts: about 40 MB for the operator (which holds the fonts twice, ADR-0009) and 19 MB for the output engine, measured on macOS Apple Silicon.
- `displays.toml` is replaced by the database; displays need adding once more in Settings.
- File → Import Text… is now Import Text to Library… and adds to the library instead of the open presentation.
- The `library` crate placeholder is replaced by `database`.

## [0.3.0] — 2026-11-22 — Phase 3: Protocol & operator window (pre-release)

Tested by hand on macOS Apple Silicon (M1 Pro) with a projector. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

### Added
- **Operator window** (Slint) with Show, Edit (placeholder) and Settings tabs:
  - slide previews per item, click or keys to go live, Clear/Black, LIVE marker
  - an output preview sidebar with display switching, and "Macros: coming soon"
  - Settings → Displays to choose where the output shows
- **Presentation files (`.opp`)**: self-contained and compressed (Brotli), with File → New / Open / Save / Save As / Import Text and an unsaved-changes prompt (ADR-0006).
- **Protocol** (version 1): a handshake with a version check; commands to load or update a presentation, move between slides, set clear/black, assign displays and shut down; events for the presentation, the live state and the displays, sent to every client (ADR-0005).
- **Local socket** shared by both apps (`crates/ipc`), one per user.
- **Process lifecycle**: the operator starts the output engine and closes it on quit. An operator crash leaves the projector showing, and the operator takes over again when restarted. An output crash is restarted on the same slide.
- ADR-0005 (protocol, socket, operator) and ADR-0006 (`.opp` format).
- **Display safety** (ADR-0007): adding a display starts a 15-second trial that the output engine reverts unless confirmed; the display being chosen is ringed in red; moving the mouse over an output window shows a ✕ that removes that display.
- A dark operator theme whose highlights use the app icon's blue-to-violet gradient.

### Changed
- The output engine is now controlled only by the operator. Its command line shrinks to `--list-displays`, `--debug` and `--help`; `--display`, `--assign`, `--unassign`, `--fade-ms` and opening text files directly are gone.
- `Esc`, window close and Cmd+Q no longer close the output engine; only the operator does.
- Opening a presentation puts nothing on screen until a slide is chosen.
- Clear and black have no buttons or keys any more (C, B and `.` do nothing); they will return as macro commands. Settings → Displays is a list of added displays with Add and Remove instead of checkboxes, and its category sidebar is on the left.
- On macOS the output engine runs as a helper without its own Dock icon, and never takes keyboard focus from the operator.
- Minimum Rust version raised to 1.95 (Slint 1.19).

## [0.2.0] — 2026-11-22 — Phase 2: Many displays (pre-release)

Tested by hand on macOS Apple Silicon (M1 Pro) with three displays: the built-in screen, a projector and an AirPlay TV. That includes unplugging and replugging the projector. CI builds and tests on macOS, Windows and Linux. Other platforms are tested before the first public release.

### Added
- Output on any number of displays at once: one window per display, sharing one GPU device. Fades start together on every display.
- Displays go by their real names (on macOS, the names from System Settings). Identical names are numbered (`LG TV #2`).
- Named screens (such as "Audience") saved in a hand-editable `displays.toml` in the OS settings folder: `--assign <screen> <display>`, `--unassign <display>`, and `--list-displays` shows the assignments.
- `--display` can be repeated and is now a one-off override of `displays.toml`.
- Hotplug: once a second the engine checks the connected displays and `displays.toml`, and opens, closes or recreates output windows to match.
- ADR-0004: display assignment, config file and hotplug.

### Known limitations
- With displays at different refresh rates, fades run at the slowest display's rate (for example 60 fps on a 120 Hz screen). Fades stay in sync.

### Changed
- **Nothing is shown until a display is assigned.** Before, the output defaulted to display 0. Now, with no assignment and no `--display`, it shows nothing and waits.
- The debug overlay scales with the display's pixel density.
- Development plan: manual testing on every platform and on the reference hardware is now only required for public releases (v1.0.0 onward). Phase pre-releases need CI on all three OSes plus hand testing on one platform. Phase 1's platform and hardware checks are deferred to Phase 10.

## [0.1.0] — 2026-11-22 — Phase 1: Words on a screen (pre-release)

Tested by hand on macOS Apple Silicon (M1 Pro) with a projector. CI builds and tests on macOS, Windows and Linux. Other platforms and the reference hardware are tested before the first public release.

### Added
- `model`: text-only `Slide` and `slides_from_text` (a blank line starts a new slide).
- `slide-render`: draws a slide into an RGBA image with `cosmic-text` and `tiny-skia`, as white centered text on black. It auto-fits the text and keeps typed line breaks when it can. Uses only the bundled Noto Sans font. PNG snapshot tests.
- `openpresenter-output`: fullscreen output on a chosen display (`--display N`, `--list-displays`). Loads slides from a text file. Keys: → / Space next, ← previous, `C` clear, `B` black, `Esc` quit.
- Presentation clicker support: Page Down / Page Up move between slides, and `.` (the "blank screen" button) toggles black.
- Crossfades between cached GPU textures (`--fade-ms`, 0 for a cut). Slides are drawn ahead of time on a background thread. Frames are drawn only while something changes.
- Keeps the display awake while running.
- macOS: the output window sits above the menu bar instead of using system fullscreen, so the menu bar and title bar never appear on the projector (ADR-0003).
- `--debug`: an on-screen frame-time overlay and detailed logs. Startup time is always logged.
- Sample slide file: `docs/samples/amazing-grace.txt` (public domain).
- ADR-0002: Phase 1 text rendering and output engine.

### Changed
- Minimum Rust version raised from 1.85 to 1.89, as required by `wgpu` 30 and `cosmic-text` 0.19 (see ADR-0002).

## [0.0.1] — 2026-11-22 — Phase 0: Foundation

### Added
- Cargo workspace with placeholder crates: `protocol`, `model`, `slide-render`, `library`, and the binaries `openpresenter` (operator) and `openpresenter-output`.
- Shared lints, formatting rules and release profile.
- GitHub Actions CI: formatting, clippy and tests on Linux, Windows and macOS; macOS Intel build; rustdoc; license and advisory checks with `cargo-deny`.
- Project docs: `README.md`, `CLAUDE.md`, `features.md`, `development_plan.md`, `CONTRIBUTING.md`.
- Architecture Decision Records with ADR-0001 (technology stack and two-process architecture).
- GPL-3.0 license, issue templates and pull request template.
- Root `CLAUDE.md` that imports `docs/CLAUDE.md`, so AI assistants load the project rules automatically.

### Fixed
- README links to the docs in `docs/` (they pointed at the repository root).
