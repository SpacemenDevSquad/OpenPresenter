# Changelog

What changed in each version, for the people who use OpenPresenter. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), with [Semantic Versioning](https://semver.org/).

Versions before 1.0 are pre-releases, tried by hand on macOS (Apple Silicon) only. Files saved by one may not open in the next.

## [Unreleased]

### Added

- **Networking and Remote Controller:** Settings → Connections can listen on the local network (port 8543 unless changed) and let devices pair as a Controller over an encrypted connection, comparing a code on both screens and giving a password if one is required, then go to the next or previous slide or one chosen from all the slides, run pinned macros, put props on and off, and start, stop and reset timers, all kept up to date on the device, in OpenPresenter's UI theme. The remote shows the live slide, drawn on the device from the playlist as last opened or saved, and says where Previous and Next are going until OpenPresenter confirms. Paired devices are listed, named by themselves, to remove. While listening it reminds to open the port in the firewall. **Networking → Web Remote** downloads the remote for other devices from GitHub, with its progress in the downloads bar, keeps it up to date and hosts it when turned on, with a QR code of its address for phones to scan; the address can be selected and copied. Displays and paired devices are listed in boxes that scroll.
- **Bible verses:** Library + → Bible Verses… (or File → Import to Library) finds verses of a downloaded translation by reference ("John 3:16") or by words, or of a YouVersion translation online by reference, and imports a run of them as a deck, filled like lyrics with raised verse numbers.
- **Raised and lowered text:** the editor's x² and x₂ buttons make text small and above or below the line, for verse numbers and footnotes.
- **Bible translations:** Settings → Media → Download Translation… downloads one from the Free Use Bible API in the background (your language listed first; offline, it says it couldn't contact the server), with progress in the top bar's downloads bar. Settings → Media also opens or purges their folder. It also keeps a YouVersion API key, with **Get a Key…**.
- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Custom aspect ratios:** Settings → Deck → Create New Ratio adds them by ratio (16:8), resolution (1920 × 1080) or a display's shape; decks, props, themes and screens can then use them.
- **Screen transitions:** a screen's Override slide transitions box gives every slide change on its displays the screen's own transition.
- **Split displays:** Settings → Displays → Edit splits a display into up to 4 × 4 outputs, for a video splitter. Each output has its own name and screen, shows in the live preview, props and macros like a display, and can be turned off.
- **Pop-out live preview:** point at the Show sidebar's output preview and click its share button to open a window showing exactly what that display shows, with its name and frame times at the top, in the operator's theme.
- **Settings → Media → Video decoder:** Auto, Hardware (VideoToolbox, Direct3D 11 or VA-API) or Software. A video the chosen decoders can't play says so.
- **Fonts travel with your files:** playlists, decks, libraries and bundles carry the fonts they use, so they look the same on another computer. Fonts whose makers don't allow sharing are left out, with a note. **Settings → Media** opens or purges the folder they are kept in.
- **Timers** in the Show tab's quick menu: + makes one that counts down a length or to a time of day. Start, stop and reset each from the list. They are kept with the library.
- **Transitions:** decks can use None, Fade, Card, Wipe, Block, Push or Confetti, with a time and, for some, a direction, in Edit → Deck. Settings → Deck sets what new decks start with: None, unless changed. A slide can override its deck's transition in Edit → Slide. Edit → Deck can rename the deck.
- **Macros:** the blocks on the right have working menus; a block dragged out keeps what they chose.
- **Macro variables:** the orange Variables blocks set a named text, number, display, prop, screen or timer. Drag the name out to use it in other blocks or in "is"; "When it changes" runs when it does. "is" also takes typed values.
- **Settings → Timers:** make, change and delete the Show tab's timers.
- **Share macros:** right-click a macro → Export Macro… saves it as a `.opm` file. Import it with File → Import Macro…, or drop or double-click it. Its prop, screen, timer and macro choices are cleared, to pick your own.
- **Uninstall:** Settings → Maintenance → Uninstall OpenPresenter… removes it, after asking whether to keep or remove its library, settings and logs. A library in a folder you chose keeps your other files there.

### Changed

- **Settings → Maintenance** holds Updates and Developer, which were their own sections.
- **Offline:** checking for updates says "Couldn't contact OpenPresenter server." instead of the network's error.
- **Typing:** with only a caret in a text box, italic, underline, strikethrough, raised and lowered apply to what you type next instead of the whole box.
- Each display fades at its own refresh rate, instead of all at the slowest one's.
- **Settings → Displays:** each display has an edit and a trash button. Edit renames it and chooses its screen.
- OpenPresenter's file icons are filled with its blue-to-violet gradient.
- Pictures and sounds are kept until purged in **Settings → Media**, instead of going once nothing used them. Purging keeps the ones the library or the open playlist uses.
- **Settings → Media** replaces Images, Video and Fonts: the video settings, then each folder (Images, Videos, Sounds, Fonts) with Open and Purge buttons. Videos and sounds now have their own folders in the media folder; ones added before are no longer found, so add them again.
- **Macros tab:** Run (▶) beside the zoom buttons runs the open macro. The macro list resizes by dragging beside it. Arrows at the canvas corners hide the list and the blocks entirely. "When this macro runs" shines green as the open macro starts. Class blocks are under Slides, and "join" under Logic.
- Settings → Library: its buttons wrap onto more rows in a small window instead of squeezing, and "No categories yet." is in the middle of its box.
- **Screens:** Hide slide content by type has Live input, apart from Videos. Hide slide content by class leaves out the slide's elements of the classes listed.
- Screens no longer have their own fade time: they change with the deck's transition.
- **Timers and the time in text boxes:** Config → Content shows a timer, with a color for when it runs past zero, or the current time, in any time zone (searched as fonts are), as AM/PM or 24HR, with or without seconds.
- **Config for every element:** each element's sections end with Config, with its class. Macros' class blocks now change slides and props too, not just screens. Any text box, not just a screen's, can show the current, previous or next slide's text. A text box's sections come in the order Layer, Size, Font, Layout, Letter Outline, Text Shadow, Rotation, Background, Outline, Config, and text boxes have Size.
- **Props come on with a transition:** None, Fade, Card, Wipe, Push or Confetti, with a time and a direction, in the Overlays tab. They go off the same way, backwards. It replaces their fade time.
- **Settings → User Interface** holds what were UI Theme and Quick Menu. It no longer offers a grid for timers: they are always a list.
- **Macros use the Show tab's timers:** timer blocks choose one of them, or take the new timer block. Start, stop, reset and add time; "When timer ends" runs however the timer was started. Create timer, count down, pause and resume are gone.
- Libraries from earlier builds are set aside, as their pictures were inside the database. Files saved by earlier builds no longer open.

### Fixed

- In a small window, the empty slide grid's text ran over the sidebars, and so did the Edit and Overlays tabs' "Nothing to edit yet".
- **Macros:** scrolling the blocks on the right moved the canvas a little, and could scroll them sideways.
- **Macros:** a selected block's outline could be hidden: under the Repeat or If it was in, or under the blocks inside it.
- **Linux:** listing sound and camera devices on two threads at once could crash OpenPresenter.
- Lines with raised, lowered or smaller text were squeezed against the line above.
- The Show sidebar's output preview showed stand-ins instead of the song's details and slide words for a display without a screen.
- **macOS:** the app icon is the same size and shape as other apps' icons, and follows the dark and tinted icon styles of macOS 26 and later.

## [0.12.0] — 2026-12-15 — Downloads, updates and a new look (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Downloads for macOS, Windows and Linux:** a signed `.dmg` for Apple Silicon Macs and one for Intel Macs, a Windows setup program, and a Linux AppImage.
- **Updates**, off until turned on in Settings → Updates. Each one is checked against the developer's signature. Install it when it is found, or automatically when OpenPresenter quits. A bar shows how far the download is, with a Cancel button. Pre-releases are offered only with Include pre-releases on.
- **File icons and double-clicking:** playlists, bundles, libraries and decks open in OpenPresenter (on Linux, with a tool such as AppImageLauncher).
- **Logs and crash files**, kept on your computer and never uploaded, with a notice after a crash. See Settings → Developer.
- **Settings → Credits:** what OpenPresenter is built with.
- **HEIC pictures (iPhone photos) on Windows and Linux**, and faster on macOS.
- **Reuse pictures, videos and sounds:** + Add Element → Image, Video or Audio lists the ones already in OpenPresenter, as large tiles with their names, with a search box. Or import a new one. Pictures keep the name of the file they came from.
- **Videos use far less of the processor:** frames are turned into colors on the graphics card (about a quarter of the processor time for 1080p).
- **Play, pause and move the live video or sound** from Show: a button and bar under the output preview, when the slide has one. Dragging the bar shows the video moving on the output as you go.
- **A + on the Library tab** makes a new deck: import one, paste its lyrics, or start with a blank one.
- **A slider for the size of the slides** in the lower right corner of Show: 2 to 5 in a row, filling it.
- **Reflow:** a Delete Slide Break button, a slider for the size of its text, and a line above each slide with its number and a ⋯ menu. It shows the playlist's dividers.
- **UI themes** (Settings → UI Theme): Violet, Dark (grays) and Orange.
- **Props in the quick menu** on Show: every prop, as a list or a grid with pictures (Settings → Quick Menu). A click puts one on every display and keeps it lit; another takes it off.
- **A new color picker** everywhere: a small pop-out where changes show at once; click outside when done.
- Drop-downs, text fields, checkboxes and sliders look like the buttons. Main buttons have the logo's colors.
- **`SHA256SUMS.txt`** with each release, to check a download.
- **Text shadows, outlines around letters and line spacing**, for a whole text box.
- **ProPresenter imports** bring in text shadows, outlines around letters, line spacing and gradients.
- **Gradients:** tick Gradient in the color pop-out of a shape or a text box to add a second color and an angle.
- **Lines** (+ Add Element), with arrowheads if you like. Click a selected line to add a point, and drag the point to curve the line. ⌘-click (Ctrl-click) selects several points; Delete takes them out.
- **+ Add Element** opens a pop-out with a symbol for every element.
- **Set Label** in a slide's right-click menu lists the last 10 labels you used, with their colors. New Label… opens a small pop-out.
- **Choose where the library is stored** in Settings → Library. It moves there with its videos, and Reset to Default moves it back.
- **Automatic library backups** in Settings → Library, off until turned on: at launch, every 30 minutes, every hour, every day or when quitting. The last 10 are kept, or as many as you choose. Back Up Now makes one at any time, and Restore Backup… brings one back.

### Changed

- **An output engine left from another version is replaced:** it quits and the window starts its own. If even that one differs, OpenPresenter says to reinstall it and quits.
- **Sidebars can be resized** on Show, Edit and Overlays: drag the gap beside them.
- **A new look:** a slim top bar with icons, glass-like panels over a dark blue and violet window, one font (Inter) on every system, and boxed switches instead of tabs. On macOS the window's buttons sit in the top bar. The playlist shows the opened file's name at the top. Arrows above the output preview change which display it shows. Pinned macros start as a list (Settings → Quick Menu has the grid).
- **Renaming** a deck or divider in the playlist types over the name in its place, with no box.
- **Empty parts of a slide** show dark squares in Edit and Overlays.
- **Slide numbers** start over in each deck.
- **Settings** are in a new order; Logging and Debug are now Developer, and Macros is Quick Menu.
- **Version 1 of the library and files.** Those from the pre-releases aren't read: an old library is renamed and kept, and OpenPresenter starts with an empty one.
- **A library from 0.14 or earlier is set aside** in the same way: pictures now keep their file names, which needs a change to its tables.
- **Playlists, decks, libraries and bundles have a new format** (version 2). Files saved by earlier pre-releases don't open. The library on your computer stays.
- Intel Macs now need only macOS 10.15 Catalina. Apple Silicon needs macOS 11.
- **Messages** show OpenPresenter's logo, or a warning sign with the logo on it. On Windows and Linux they are in the UI theme.

### Fixed

- **The app icon on macOS:** its screen filled most of the square. It is now the logo's size again, and centered.
- **macOS 10.15 Catalina:** OpenPresenter wouldn't open, because its file dialogs needed macOS 11.
- **A second Apple logo in Catalina's menu bar** at launch, until another app was clicked.
- **Restoring a bad backup:** a damaged one, or one from an earlier build, is now refused with a message before OpenPresenter quits, and the library stays as it was. One from an earlier build used to be restored and then set aside, leaving an empty library.
- **Stuck on "Starting output…" with high CPU** when an older output engine was still running: the window tried to reconnect without pause and filled the log.
- **Settings' sidebar** scrolls when the window is too low for it.
- **Selecting text on a slide:** every second click, and most drags, were lost. A double-click now selects its word the first time, and a third click selects the line.
- A slightly shaky double-click no longer nudges the text box.
- **Linux:** the arrow keys and other shortcuts work again right after Open Recent, an import or an export.

## [0.11.0] — 2026-11-27 — Macros (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Macros:** snap blocks together on the new Macros tab to build your own shortcuts. They move through slides and decks, black out or clear displays, put props on and off, change screens and volumes, wait, repeat, and decide with "if" blocks. Pin one to the Show tab and click to run it.
- **Timers** in macros: count down for a length or until a time, shown on any screen.
- **Hotkeys** that run macros even while another app is in front, and Settings → Hotkeys to change the key of every command.
- **Live Input:** a camera, capture card, sound input or one of the computer's displays on a slide, with a small preview in the editor.
- **Cropping** for pictures, videos and live pictures.
- **Volumes** for Audio Output and Audio Monitoring.
- Screens can choose which kinds of elements they hide.
- Displays can be renamed.

### Changed

- Redo is ⌘⇧Z on a Mac and Ctrl+Y elsewhere.
- Reflow's text is larger.

## [0.10.0] — 2026-11-26 — Reflow and snapping (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Reflow:** edit the words on every slide from one list, split slides and join them.
- **Snapping** with guide lines while moving and resizing, and arrow keys for small moves.
- **Rotation** for every element but sounds.
- **Triangles, stars and hearts.**
- **An element list** to select, reorder and hide elements.

### Changed

- Deleting slides and elements takes ⌘Delete (Delete on Windows and Linux), so a stray Backspace deletes nothing.

### Fixed

- Disable in the Edit tab's slide menu did nothing.
- Resize handles couldn't be grabbed under another element.

## [0.9.0] — 2026-11-25 — Video, sound and autosaving (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Videos on slides**, any number, also behind lyrics. They play at once and convert in the background. Set the start, end, skipped parts, loop, brightness and volume of each.
- **Sounds on slides**, and **animated GIFs** that play.
- **Settings → Audio:** choose the device for the audience, and another for previews.
- **Autosave**, Open Recent, and the last playlist reopened at start.
- **Bundles** (`.opb`): a playlist with its videos in one file. Library files carry their videos too.
- Drop pictures, videos and sounds onto a slide in the Show tab.

On an M1 Pro, 25 videos on one slide stayed smooth at 4K, using about 1.3 processor cores.

## [0.8.0] — 2026-11-24 — Pictures, props, themes, PowerPoint and screens (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Pictures on slides**, made small, with personal details removed.
- **The Overlays tab:** props (ready-made overlays), themes (how imported songs look) and screens (a view of its own for each display).
- **PowerPoint import:** each slide becomes a picture, drawn by PowerPoint or LibreOffice.
- **Apply Theme…** for existing slides.
- Circles, size fields, limits for Autosize, and select all.

## [0.7.0] — 2026-11-24 — Text import (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **Lyrics import:** a SongSelect download becomes a deck with labeled sections and CCLI details.

## [0.6.0] — 2026-11-24 — ProPresenter import (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **ProPresenter 7 import:** songs, library folders and playlists, with their layout and styling. Anything that couldn't come over is listed.
- **Styled text:** type on the slide as it will look, and style single words.
- **Disabled slides**, deck files (`.opd`), song details and vertical alignment.
- Drop files on the window to import them.

## [0.5.0] — 2026-11-23 — Polish (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- Reorder slides by dragging.
- **Slide labels and colors** for sections.
- The Show grid follows the live slide.
- A tidier menu bar and editor toolbar, a Window menu, Cut, and tooltips.

### Fixed

- Justified text reaches both edges on every line.
- Choosing a weight a font doesn't have no longer changes the font.

## [0.4.0] — 2026-11-23 — Library and editor (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **The library:** every deck in one place, with categories, search, and whole-library export and import.
- **The slide editor:** text boxes and rectangles, 11 included fonts, a color wheel, and several elements at once.
- Undo, redo, copy, paste and duplicate.
- Playlist dividers, and an aspect ratio and fade time for each deck.

### Changed

- Songs are called **decks**: any group of slides.

## [0.3.0] — 2026-11-22 — Operator window (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- **The operator window:** slide previews, live control and settings.
- **Playlist files** (`.opp`).
- **Crash safety:** the projector keeps showing if the operator crashes, and the output restarts on the same slide if it does.
- **Safe display adding:** it reverts after 15 seconds unless confirmed.

## [0.2.0] — 2026-11-22 — Many displays (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- Any number of displays at once, fading together, restored when plugged back in.

## [0.1.0] — 2026-11-22 — Words on a screen (pre-release)

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- Lyrics from a text file on a projector, with smooth crossfades, keyboard and clicker control.

## [0.0.1] — 2026-11-22 — Foundation

### Added

- **Song info:** a text box's Config → Content → Song info shows the live song's author, copyright and CCLI song number, and the church's CCLI license number from **Settings → Deck → CCLI license #**.
- The project's structure, checks, license and documentation.
