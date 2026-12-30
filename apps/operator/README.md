# Operator app

The window people work in: it builds presentations and playlists, edits slides and runs the show.

## Files in `src/`

| File | What it does |
|---|---|
| [`src/main.rs`](src/main.rs) | Starts the program: reads the options, starts the logs and opens the window. |
| [`src/startup.rs`](src/startup.rs) | Starts everything in order, shows the window until it closes, and ends. |
| [`src/cli.rs`](src/cli.rs) | Reads the command-line options and the files to open. |
| [`src/connection.rs`](src/connection.rs) | Keeps the link to the output engine up, on a thread of its own, and starts the engine if it isn't running; on a mirror, hands commands to the master instead. |
| [`src/connection/version_check.rs`](src/connection/version_check.rs) | What a failed handshake means: an old engine making way, a broken install, or an engine too old to answer. |
| [`src/previews.rs`](src/previews.rs) | Draws the small pictures of slides on a background thread, and measures text there. |
| [`src/messages/mod.rs`](src/messages/mod.rs) | Messages that tell or ask something; what comes after the answer runs in a callback, since on Linux nothing waits for it. |
| [`src/messages/linux.rs`](src/messages/linux.rs) | Linux: shows messages one at a time in the window's own dialog, or in a window of their own before it opens. |
| [`src/messages/look.rs`](src/messages/look.rs) | Windows: gives the dialogs crate the UI theme's colors and font. |
| [`src/hotkeys.rs`](src/hotkeys.rs) | Registers the keys that run macros, even while another app is in front. |
| [`src/settings_search/mod.rs`](src/settings_search/mod.rs) | Settings' search bar: finding a setting by name, and going to it, scrolled into view and highlighted. |
| [`src/settings_search/entries.rs`](src/settings_search/entries.rs) | Every setting the search finds, and where it is. |
| [`src/credits/mod.rs`](src/credits/mod.rs) | Lists the projects and fonts shown in Settings → Credits, with their licenses, under their headings. |
| [`src/credits/libraries.rs`](src/credits/libraries.rs) | The libraries that draw, read and save. |
| [`src/credits/app.rs`](src/credits/app.rs) | The libraries for the rest of the app, and for the network. |
| [`src/credits/fonts.rs`](src/credits/fonts.rs) | The bundled fonts. |

## `src/callbacks/`

Connects the window to the controller: each file takes the clicks and typing of one part of the window and calls the controller function that does the work.

| File | What it does |
|---|---|
| [`src/callbacks/mod.rs`](src/callbacks/mod.rs) | Connects all the groups below, and holds what they share. |
| [`src/callbacks/window.rs`](src/callbacks/window.rs) | Undo, the Edit and Window menus, links and quitting. |
| [`src/callbacks/files.rs`](src/callbacks/files.rs) | The File menu. |
| [`src/callbacks/show.rs`](src/callbacks/show.rs) | The slide grid and the picture of the output beside it. |
| [`src/callbacks/timers.rs`](src/callbacks/timers.rs) | The Show tab's Timers, and the window that makes one. |
| [`src/callbacks/playlist.rs`](src/callbacks/playlist.rs) | The sidebar's Playlist and Reflow tabs. |
| [`src/callbacks/library.rs`](src/callbacks/library.rs) | The sidebar's Library tab, and Settings → Library. |
| [`src/callbacks/editor.rs`](src/callbacks/editor.rs) | The slide editor on the Edit and Overlays tabs. |
| [`src/callbacks/looks.rs`](src/callbacks/looks.rs) | Gradients, the outline and shadow of letters, and lines, in the editor. |
| [`src/callbacks/overlays.rs`](src/callbacks/overlays.rs) | The props in the quick menu. |
| [`src/callbacks/macros.rs`](src/callbacks/macros.rs) | The Macros tab, and the macros' hotkeys. |
| [`src/callbacks/displays.rs`](src/callbacks/displays.rs) | Settings → Displays, and its dialogs. |
| [`src/callbacks/network.rs`](src/callbacks/network.rs) | Settings → Connections → Networking and Remote Control. |
| [`src/callbacks/mirroring.rs`](src/callbacks/mirroring.rs) | Settings → Connections → Mirroring, the Connection menu's dialog, and the toasts' X. |
| [`src/callbacks/commands.rs`](src/callbacks/commands.rs) | The commands' keys in Settings → Hotkeys. |
| [`src/callbacks/settings.rs`](src/callbacks/settings.rs) | The rest of Settings → Configuration, and the sizes that are remembered. |
| [`src/callbacks/credits.rs`](src/callbacks/credits.rs) | Fills Settings → Credits. |
| [`src/callbacks/dialogs.rs`](src/callbacks/dialogs.rs) | The answers to every dialog, and the New Label pop-out. |

## `src/commands/`

The operator's commands, such as Undo and Next Slide, and the keys for them.

| File | What it does |
|---|---|
| [`src/commands/mod.rs`](src/commands/mod.rs) | Tells which command a pressed key belongs to. |
| [`src/commands/list.rs`](src/commands/list.rs) | Lists every command with its usual keys on each system. |
| [`src/commands/keys.rs`](src/commands/keys.rs) | Translates keys between how the system, Slint and the settings write them. |

## `src/opening/`

Files that are opened from outside the window.

| File | What it does |
|---|---|
| [`src/opening/drops.rs`](src/opening/drops.rs) | Takes in files dragged onto the window. |
| [`src/opening/opened_files.rs`](src/opening/opened_files.rs) | Takes in files opened from the system, such as by a double-click. |
| [`src/opening/instance.rs`](src/opening/instance.rs) | Keeps one operator per user: a second copy hands its files to the first. |
| [`src/opening/library.rs`](src/opening/library.rs) | Before the library is opened: finishes moving or restoring it, and asks what to do if its folder is missing. |
| [`src/opening/restart.rs`](src/opening/restart.rs) | Closes OpenPresenter and opens it again. |

## `src/window/`

The window itself, and what each system needs for it.

| File | What it does |
|---|---|
| [`src/window/fonts.rs`](src/window/fonts.rs) | Gives Slint the fonts the window is drawn with. |
| [`src/window/menu.rs`](src/window/menu.rs) | The commands of the Window menu. |
| [`src/window/menu_pictures.rs`](src/window/menu_pictures.rs) | macOS: makes the pictures in menus show, such as the labels' colors. |
| [`src/window/macos.rs`](src/window/macos.rs) | Makes the Window menu a real macOS one, and receives files opened from Finder. |
| [`src/window/bar_press.rs`](src/window/bar_press.rs) | Tells a click, a drag and a double-click on the top bar apart. |
| [`src/window/title_bar_watcher.rs`](src/window/title_bar_watcher.rs) | Hears from macOS when the window's buttons have moved, and when full screen begins or ends. |
| [`src/window/title_bar.rs`](src/window/title_bar.rs) | Makes the top bar the window's title bar on macOS. |

## `src/controller/`

The operator's state and behavior: what is open, what is live, and what every button and menu item does. The files here are shared by the whole controller. Each folder in it has a section below.

| File | What it does |
|---|---|
| [`src/controller/mod.rs`](src/controller/mod.rs) | The controller itself: everything it keeps, and how it is made. |
| [`src/controller/shared.rs`](src/controller/shared.rs) | Holds the app's one controller, and lets callbacks and other threads reach it. |
| [`src/controller/downloads.rs`](src/controller/downloads.rs) | The top bar's downloads bar, shared by Bible translations and the Web Remote. |
| [`src/controller/history.rs`](src/controller/history.rs) | Keeps the steps for Undo and Redo, and gives them someone else's changes. |
| [`src/controller/window.rs`](src/controller/window.rs) | Brings the window to the front, opens links and shows error messages. |
| [`src/controller/toasts.rs`](src/controller/toasts.rs) | Short news in the window's corner, gone after 15 seconds or with its X. |

## `src/controller/editor/`

The slide editor: choosing, moving, drawing and typing in what is on a slide, and filling the toolbar.

| File | What it does |
|---|---|
| [`src/controller/editor/mod.rs`](src/controller/editor/mod.rs) | The start of the editor: how it works and which parts it has. |
| [`src/controller/editor/state.rs`](src/controller/editor/state.rs) | What the editor remembers while it is open. |
| [`src/controller/editor/opening.rs`](src/controller/editor/opening.rs) | Opens the editor on a presentation, a slide, or a prop, theme or screen. |
| [`src/controller/editor/edited_slide.rs`](src/controller/editor/edited_slide.rs) | Finds the slide being edited, and saves its changes. |
| [`src/controller/editor/drawing.rs`](src/controller/editor/drawing.rs) | Has the edited slide drawn again when it changes. |
| [`src/controller/editor/toolbar.rs`](src/controller/editor/toolbar.rs) | Fills the toolbar with the settings of what is selected. |
| [`src/controller/editor/adding.rs`](src/controller/editor/adding.rs) | Adds elements to a slide. |
| [`src/controller/editor/selection.rs`](src/controller/editor/selection.rs) | Selects elements, one or several. |
| [`src/controller/editor/slide_transition.rs`](src/controller/editor/slide_transition.rs) | A slide's own transition, instead of its deck's. |
| [`src/controller/editor/slide_actions.rs`](src/controller/editor/slide_actions.rs) | The Slides tab's Slide Actions: adding, changing and removing a slide's triggers, and showing them. |
| [`src/controller/editor/moving.rs`](src/controller/editor/moving.rs) | Moves elements, by dragging or with the keys. |
| [`src/controller/editor/resizing.rs`](src/controller/editor/resizing.rs) | Resizes elements, by their handles or by typing a size. |
| [`src/controller/editor/rotating.rs`](src/controller/editor/rotating.rs) | Turns elements. |
| [`src/controller/editor/snapping.rs`](src/controller/editor/snapping.rs) | Finds the edges and centers that an element snaps to. |
| [`src/controller/editor/dragging.rs`](src/controller/editor/dragging.rs) | Keeps moving and resizing smooth, by moving a picture of the element instead of drawing the whole slide. |
| [`src/controller/editor/crop.rs`](src/controller/editor/crop.rs) | Crops pictures, videos and live pictures. |
| [`src/controller/editor/lines.rs`](src/controller/editor/lines.rs) | Lines: their arrowheads, and what the window shows of them. |
| [`src/controller/editor/line_points.rs`](src/controller/editor/line_points.rs) | The points of a line: choosing, moving, adding and deleting them. |
| [`src/controller/editor/layers.rs`](src/controller/editor/layers.rs) | The list of elements, and which is in front. |
| [`src/controller/editor/colors.rs`](src/controller/editor/colors.rs) | Changes the colors of elements. |
| [`src/controller/editor/gradients.rs`](src/controller/editor/gradients.rs) | Turns a color into a gradient, and sets its second color and angle. |
| [`src/controller/editor/outline.rs`](src/controller/editor/outline.rs) | Changes outlines and rounded corners, and shows them in the toolbar. |
| [`src/controller/editor/fonts.rs`](src/controller/editor/fonts.rs) | Lists and changes fonts and weights. |
| [`src/controller/editor/font_size.rs`](src/controller/editor/font_size.rs) | Changes the size of text, and works out Autosize. |
| [`src/controller/editor/text_style.rs`](src/controller/editor/text_style.rs) | Changes how text looks: bold, italic, alignment and so on. |
| [`src/controller/editor/text_effects.rs`](src/controller/editor/text_effects.rs) | Changes line spacing, and the outline and shadow of letters. |
| [`src/controller/editor/text_source.rs`](src/controller/editor/text_source.rs) | Sets where a text box gets its text, and the class name that macros use. |
| [`src/controller/editor/config.rs`](src/controller/editor/config.rs) | Shows the Config section for the selected element, and lists the time zones. |
| [`src/controller/editor/live_text.rs`](src/controller/editor/live_text.rs) | A text box showing a timer or the time: which timer, its overtime color, and the time's zone and format. |
| [`src/controller/editor/text_editing.rs`](src/controller/editor/text_editing.rs) | Starts and ends typing on a slide. |
| [`src/controller/editor/typing/mod.rs`](src/controller/editor/typing/mod.rs) | Typing on the slide: the caret, the selection and the changed text. |
| [`src/controller/editor/typing/next_style.rs`](src/controller/editor/typing/next_style.rs) | Italic, underline, strikethrough, raised and lowered chosen with only a caret: kept for the text typed next. |
| [`src/controller/editor/typing/presses.rs`](src/controller/editor/typing/presses.rs) | Tells clicks, double-clicks and drags on text apart. |
| [`src/controller/editor/typing/words.rs`](src/controller/editor/typing/words.rs) | Finds the word or line at a place in the text. |
| [`src/controller/editor/media.rs`](src/controller/editor/media.rs) | Adds and changes pictures, videos and sounds on a slide. |
| [`src/controller/editor/stored_media.rs`](src/controller/editor/stored_media.rs) | Lists the pictures, videos or sounds already stored, for + Add Element, and filters them by name. |
| [`src/controller/editor/deck_settings.rs`](src/controller/editor/deck_settings.rs) | Changes the size, transition and song details of the whole presentation. |
| [`src/controller/editor/live/mod.rs`](src/controller/editor/live/mod.rs) | The settings of a Live Input, with a preview of it. |
| [`src/controller/editor/live/inputs.rs`](src/controller/editor/live/inputs.rs) | Lists the cameras, displays and sound inputs to choose from. |
| [`src/controller/editor/live/wave.rs`](src/controller/editor/live/wave.rs) | Draws the line that shows how loud a sound input is. |

## `src/controller/files/`

Opening, saving, importing and exporting files.

| File | What it does |
|---|---|
| [`src/controller/files/playlist_file.rs`](src/controller/files/playlist_file.rs) | New, Open, Save and Save As, and the window's title. |
| [`src/controller/files/recent.rs`](src/controller/files/recent.rs) | Remembers the last playlists, for File → Open Recent and the next start. |
| [`src/controller/files/bundle.rs`](src/controller/files/bundle.rs) | Opens and exports OpenPresenter Bundles. |
| [`src/controller/files/dropped.rs`](src/controller/files/dropped.rs) | Decides what to do with each file dropped on the window. |
| [`src/controller/files/powerpoint.rs`](src/controller/files/powerpoint.rs) | Imports PowerPoint files as pictures of their slides. |
| [`src/controller/files/propresenter.rs`](src/controller/files/propresenter.rs) | Imports ProPresenter songs, folders and playlists. |

## `src/controller/library/`

The library of presentations.

| File | What it does |
|---|---|
| [`src/controller/library/mod.rs`](src/controller/library/mod.rs) | The start of the library: how it and its dialogs work. |
| [`src/controller/library/sidebar.rs`](src/controller/library/sidebar.rs) | Fills the sidebar's Library tab, and searches it. |
| [`src/controller/library/decks.rs`](src/controller/library/decks.rs) | Opens, adds, makes, renames and deletes presentations. |
| [`src/controller/library/adding.rs`](src/controller/library/adding.rs) | Adds several presentations at once, asking when a title is taken. |
| [`src/controller/library/categories.rs`](src/controller/library/categories.rs) | Manages categories, and puts presentations in them. |
| [`src/controller/library/changing.rs`](src/controller/library/changing.rs) | Moves the library to another folder, and shows how far it is. |
| [`src/controller/library/dialogs.rs`](src/controller/library/dialogs.rs) | Asks the library's questions and acts on the answers. |
| [`src/controller/library/files.rs`](src/controller/library/files.rs) | Imports and exports presentations and whole libraries. |
| [`src/controller/library/text_import.rs`](src/controller/library/text_import.rs) | Imports lyrics, from text files or pasted. |
| [`src/controller/library/verses/mod.rs`](src/controller/library/verses/mod.rs) | Imports chosen Bible verses as a deck, after a theme and a category. |
| [`src/controller/library/verses/dialog.rs`](src/controller/library/verses/dialog.rs) | The Bible Verses dialog: searching and choosing verses, and importing them. |
| [`src/controller/library/verses/translations.rs`](src/controller/library/verses/translations.rs) | The dialog's translations: downloaded, then YouVersion's, searched and chosen. |
| [`src/controller/library/verses/reading.rs`](src/controller/library/verses/reading.rs) | Reads the chosen translation: a downloaded file, or YouVersion's outline and chapters. |
| [`src/controller/library/verses/shown.rs`](src/controller/library/verses/shown.rs) | What the Bible Verses dialog shows: its rows and messages. |
| [`src/controller/library/verses/filling.rs`](src/controller/library/verses/filling.rs) | Fills slides with verses like lyrics, with raised verse numbers. |
| [`src/controller/library/verses/passage.rs`](src/controller/library/verses/passage.rs) | The verses chosen, with their title, notice and numbers. |

## `src/controller/macros/`

Making macros out of blocks, and running them, in the window. The blocks themselves and running a macro step by step are in `crates/macros`.

| File | What it does |
|---|---|
| [`src/controller/macros/mod.rs`](src/controller/macros/mod.rs) | The start of the macros: how their parts fit together. |
| [`src/controller/macros/state.rs`](src/controller/macros/state.rs) | What the Macros tab remembers. |
| [`src/controller/macros/list.rs`](src/controller/macros/list.rs) | The list of macros: adding, renaming, sorting, pinning and deleting. |
| [`src/controller/macros/sharing.rs`](src/controller/macros/sharing.rs) | Exports a macro as a `.opm` file, and imports them. |
| [`src/controller/macros/blocks.rs`](src/controller/macros/blocks.rs) | Does what is done with the blocks of the open macro, and saves it. |
| [`src/controller/macros/show_blocks.rs`](src/controller/macros/show_blocks.rs) | Shows the blocks, and fills the menus in them. |
| [`src/controller/macros/hotkeys.rs`](src/controller/macros/hotkeys.rs) | Sets a hotkey for each macro. |
| [`src/controller/macros/running.rs`](src/controller/macros/running.rs) | Runs macros, with their variables and "When it changes" stacks. |
| [`src/controller/macros/performing.rs`](src/controller/macros/performing.rs) | Carries out what a running macro asks for. |
| [`src/controller/macros/slide_actions.rs`](src/controller/macros/slide_actions.rs) | Runs a slide's actions when a different slide goes live. |
| [`src/controller/macros/timers/mod.rs`](src/controller/macros/timers/mod.rs) | What timer blocks do to the Show tab's timers, their "When timer ends" stacks, and the text boxes showing a timer. |

## `src/controller/quick_timers/`

The Show tab's Timers: kept in the library, started, stopped and reset from the list. Separate from the timers macro blocks make.

| File | What it does |
|---|---|
| [`src/controller/quick_timers/mod.rs`](src/controller/quick_timers/mod.rs) | Reads the timers when first needed, starts, stops and resets them, and shows their times while one runs; notices timers ending. |
| [`src/controller/quick_timers/dialog.rs`](src/controller/quick_timers/dialog.rs) | The window that makes or changes a timer, and deleting one. |

## `src/controller/networking/`

Settings → Connections → Networking and Remote Control (ADR-0023): when the network server runs, the paired remotes, and doing what they ask. The `network` crate does the serving.

| File | What it does |
|---|---|
| [`src/controller/networking/mod.rs`](src/controller/networking/mod.rs) | The server while it runs, and the devices connected to it. |
| [`src/controller/networking/listening.rs`](src/controller/networking/listening.rs) | The Networking switch and port: starting and stopping the server on threads of their own, at launch too, saying why a port can't be used, and the firewall reminder. |
| [`src/controller/networking/web_remote.rs`](src/controller/networking/web_remote.rs) | The Web Remote: the oldest browsers it works in, downloading it or checking for updates on a thread of its own (progress in the downloads bar), at launch if asked, deleting it, its version and size, and the Host Web Remote switch. |
| [`src/controller/networking/remote.rs`](src/controller/networking/remote.rs) | The Remote Controller switches and password, the signing key remotes check, devices pairing now with their codes (and stopping them), the paired devices (named by themselves, removed here). |
| [`src/controller/networking/controls.rs`](src/controller/networking/controls.rs) | What Controllers see (Previous and Next, the live slide, pinned macros, props, timers), kept up to date once one signs in, and doing what they ask. |
| [`src/controller/networking/qr.rs`](src/controller/networking/qr.rs) | The Web Remote's address as a QR code beside its section, while it is hosted, for a phone's camera to open. |
| [`src/controller/networking/playlist.rs`](src/controller/networking/playlist.rs) | The open playlist offered to remotes, so they draw the live slide: its slides, pictures, videos' posters and fonts, gathered on a thread once edits settle and read when a device asks. |

## `src/controller/mirroring/`

Mirroring (ADR-0024): other OpenPresenters editing this one's playlist live, or this one editing another's. The `network` crate carries the bytes.

| File | What it does |
|---|---|
| [`src/controller/mirroring/mod.rs`](src/controller/mirroring/mod.rs) | Hosting or joined; the playlist as the others last saw it; sending edits a moment after they are made, and applying others' while keeping the undo history. |
| [`src/controller/mirroring/changes.rs`](src/controller/mirroring/changes.rs) | What changed in a playlist, element by element, found by tags, and applying it to another copy so changes made at once both survive. |
| [`src/controller/mirroring/wire.rs`](src/controller/mirroring/wire.rs) | What the master's and mirrors' operators say to each other, and the tags a playlist doesn't carry. |
| [`src/controller/mirroring/media.rs`](src/controller/mirroring/media.rs) | The pictures, sounds, fonts and videos' records sent with the playlist, each once. |
| [`src/controller/mirroring/videos.rs`](src/controller/mirroring/videos.rs) | Videos' records and posters for everyone's editor, and a mirror's new video file pulled to the master a part at a time. |
| [`src/controller/mirroring/place.rs`](src/controller/mirroring/place.rs) | Keeping the open slide and the selection in place while someone else's change moves things. |
| [`src/controller/mirroring/hosting.rs`](src/controller/mirroring/hosting.rs) | The master's side: mirrors pairing and signed in, the playlist each gets, their changes passed on, and what they may do live. |
| [`src/controller/mirroring/joining.rs`](src/controller/mirroring/joining.rs) | The mirror's side: the dialog that connects, pairs and remembers the master, never while mirrors are connected here. |
| [`src/controller/mirroring/following.rs`](src/controller/mirroring/following.rs) | A mirror following its master: its own playlist set aside and brought back, and live controls sent to the master. |
| [`src/controller/mirroring/settings.rs`](src/controller/mirroring/settings.rs) | Settings → Connections → Mirroring: the switches, password, paired mirrors, and this person's name and color. |
| [`src/controller/mirroring/people.rs`](src/controller/mirroring/people.rs) | The highlight colors to choose from, written and sent, and a person's initials. |
| [`src/controller/mirroring/presence.rs`](src/controller/mirroring/presence.rs) | Who else is editing: their faces in the top bar and on the slides they have open, in the color of whoever there edited last. |
| [`src/controller/mirroring/quick.rs`](src/controller/mirroring/quick.rs) | The master's pinned macros, props and timers on its mirrors, and their presses run on the master. |
| [`src/controller/mirroring/locks.rs`](src/controller/mirroring/locks.rs) | Who holds which elements: telling the others, letting go of one the master gave someone else, and which can't be selected here. |
| [`src/controller/mirroring/live_inputs.rs`](src/controller/mirroring/live_inputs.rs) | A mirror's Live Inputs: the master's devices to choose from, and the master's preview of one, five small pictures a second. |
| [`src/controller/mirroring/computer_name.rs`](src/controller/mirroring/computer_name.rs) | The computer's name, which a person's name starts as. |

## `src/controller/media/`

Pictures, videos and sounds: storing them, converting videos, and the Playback window.

| File | What it does |
|---|---|
| [`src/controller/media/images.rs`](src/controller/media/images.rs) | Stores pictures in the library, and lists the ones the operator has open. |
| [`src/controller/media/image_settings.rs`](src/controller/media/image_settings.rs) | Settings → Media: the pictures' folder's size, opening it, and purging unused pictures. |
| [`src/controller/media/fonts.rs`](src/controller/media/fonts.rs) | Fonts carried in files: which to carry when saving, the note about fonts left out, and putting carried fonts this computer lacks in the fonts folder. |
| [`src/controller/media/font_settings.rs`](src/controller/media/font_settings.rs) | Settings → Media: the fonts folder's size, opening it, and purging unused fonts on a background thread. |
| [`src/controller/media/folders.rs`](src/controller/media/folders.rs) | What Settings → Media's folders share: showing them all, a folder's size, opening it, asking before a purge, and where a video or sound that came inside a file goes. |
| [`src/controller/media/sounds.rs`](src/controller/media/sounds.rs) | Packs sounds into files being saved, and stores those of opened files. |
| [`src/controller/media/sound_settings.rs`](src/controller/media/sound_settings.rs) | Settings → Media: the sounds' folder's size, opening it, and purging unused sounds. |
| [`src/controller/media/scripture/mod.rs`](src/controller/media/scripture/mod.rs) | The start of Bible translations: the list on offer, and the downloads waiting. |
| [`src/controller/media/scripture/settings.rs`](src/controller/media/scripture/settings.rs) | Settings → Media: the Scripture folder's size, opening and purging it, and the key's field. |
| [`src/controller/media/scripture/catalog.rs`](src/controller/media/scripture/catalog.rs) | The Download Translation pop-up: fetching the list off the window thread, and searching it. |
| [`src/controller/media/scripture/downloads.rs`](src/controller/media/scripture/downloads.rs) | Downloads translations one at a time in the background, shown in the downloads bar. |
| [`src/controller/media/scripture/youversion.rs`](src/controller/media/scripture/youversion.rs) | The YouVersion API key, and the page for getting one. |
| [`src/controller/media/audio.rs`](src/controller/media/audio.rs) | Settings → Audio: the devices for output and for monitoring. |
| [`src/controller/media/videos/mod.rs`](src/controller/media/videos/mod.rs) | The start of the videos: what happens to one that is added. |
| [`src/controller/media/videos/adding.rs`](src/controller/media/videos/adding.rs) | Adds videos, and makes the picture that stands for each. |
| [`src/controller/media/videos/converting.rs`](src/controller/media/videos/converting.rs) | Converts videos in the background. |
| [`src/controller/media/videos/decoder.rs`](src/controller/media/videos/decoder.rs) | Keeps Settings → Media → Video decoder, and sends it to the output engine. |
| [`src/controller/media/videos/stored.rs`](src/controller/media/videos/stored.rs) | Finds the videos in the library, and deletes old copies. |
| [`src/controller/media/videos/settings.rs`](src/controller/media/videos/settings.rs) | Settings → Media: the video settings, and the videos' folder. |
| [`src/controller/media/playback/mod.rs`](src/controller/media/playback/mod.rs) | The start of the Playback window, where a video's start, end and skips are chosen. |
| [`src/controller/media/playback/window.rs`](src/controller/media/playback/window.rs) | Opens and closes the Playback window. |
| [`src/controller/media/playback/session.rs`](src/controller/media/playback/session.rs) | Keeps the video that is open in it. |
| [`src/controller/media/playback/controls.rs`](src/controller/media/playback/controls.rs) | Plays, seeks and changes the volume. |
| [`src/controller/media/playback/trimming.rs`](src/controller/media/playback/trimming.rs) | Sets where the video starts and stops, and the parts it skips. |
| [`src/controller/media/playback/times.rs`](src/controller/media/playback/times.rs) | Reads and writes times. |

## `src/controller/output/`

The output engine and its displays, as the operator sees them.

| File | What it does |
|---|---|
| [`src/controller/output/splits.rs`](src/controller/output/splits.rs) | How displays are split into outputs: kept, sent to the output engine, and listed as displays. |
| [`src/controller/output/link.rs`](src/controller/output/link.rs) | Takes in what the output engine reports, and tells it everything when it connects. |
| [`src/controller/output/displays.rs`](src/controller/output/displays.rs) | Chooses which displays are used, and tries a new one before keeping it. |
| [`src/controller/output/display_edit.rs`](src/controller/output/display_edit.rs) | The display edit dialog: its name, screen and outputs, kept on Save. |
| [`src/controller/output/display_names.rs`](src/controller/output/display_names.rs) | Keeps the names people give displays and their outputs. |
| [`src/controller/output/preview.rs`](src/controller/output/preview.rs) | Shows the picture of what a display is showing, asks for its pop-out window, and sends how pop-outs look. |
| [`src/controller/output/playback.rs`](src/controller/output/playback.rs) | The play button and bar under that picture, for the live slide's video or sound. |

## `src/controller/overlays/`

Props, themes and screens: the slides made on the Overlays tab, and using them.

| File | What it does |
|---|---|
| [`src/controller/overlays/props.rs`](src/controller/overlays/props.rs) | The props in the quick menu: shows one on the displays, or takes it off. |
| [`src/controller/overlays/themes.rs`](src/controller/overlays/themes.rs) | The theme dialog, for importing lyrics and for changing slides on the Show tab. |
| [`src/controller/overlays/designs/mod.rs`](src/controller/overlays/designs/mod.rs) | The start of the Overlays tab: what props, themes and screens have in common. |
| [`src/controller/overlays/designs/state.rs`](src/controller/overlays/designs/state.rs) | What the Overlays tab remembers. |
| [`src/controller/overlays/designs/list.rs`](src/controller/overlays/designs/list.rs) | Adds, copies, renames and deletes them. |
| [`src/controller/overlays/designs/options.rs`](src/controller/overlays/designs/options.rs) | Changes their size and fade, and what a screen hides. |
| [`src/controller/overlays/designs/drawing.rs`](src/controller/overlays/designs/drawing.rs) | Draws their small pictures. |
| [`src/controller/overlays/designs/saving.rs`](src/controller/overlays/designs/saving.rs) | Saves them, with Undo and Redo. |

## `src/controller/playlist/`

The sidebar's Playlist and Reflow tabs.

| File | What it does |
|---|---|
| [`src/controller/playlist/list.rs`](src/controller/playlist/list.rs) | The Playlist tab: adding, moving and selecting presentations and dividers. |
| [`src/controller/playlist/items.rs`](src/controller/playlist/items.rs) | The ⋯ menu of a presentation: rename, add to the library or remove. |
| [`src/controller/playlist/reflow.rs`](src/controller/playlist/reflow.rs) | The Reflow tab: fixing the words of every slide as plain text. |
| [`src/controller/playlist/reflow_rows.rs`](src/controller/playlist/reflow_rows.rs) | The Reflow tab's rows, one per text box, from the playlist. |

## `src/controller/settings/`

The Settings tab. Audio, video, library and macro settings are with their features instead.

| File | What it does |
|---|---|
| [`src/controller/settings/backups/mod.rs`](src/controller/settings/backups/mod.rs) | Makes backups of the library when they are due. |
| [`src/controller/settings/backups/options.rs`](src/controller/settings/backups/options.rs) | When backups are made, where, and how many are kept. |
| [`src/controller/settings/backups/restoring.rs`](src/controller/settings/backups/restoring.rs) | Restores a backup. |
| [`src/controller/settings/commands.rs`](src/controller/settings/commands.rs) | The key of each command, in Settings → Hotkeys. |
| [`src/controller/settings/deck_defaults.rs`](src/controller/settings/deck_defaults.rs) | The size, transition and other choices that new presentations start with. |
| [`src/controller/settings/ccli_license.rs`](src/controller/settings/ccli_license.rs) | Settings → Deck → CCLI license #: keeps the church's license number and sends it to the output engine. |
| [`src/controller/settings/slide_sizes.rs`](src/controller/settings/slide_sizes.rs) | The slide sizes every Aspect ratio menu offers: the presets and the user's own. |
| [`src/controller/settings/logging.rs`](src/controller/settings/logging.rs) | The logs folder, detailed logs, and the notice after a crash. |
| [`src/controller/settings/quick_menu.rs`](src/controller/settings/quick_menu.rs) | Whether macros, props and timers show as a grid or a list. |
| [`src/controller/settings/saving.rs`](src/controller/settings/saving.rs) | Autosaving. |
| [`src/controller/settings/sizes.rs`](src/controller/settings/sizes.rs) | Remembers the sizes people set by dragging. |
| [`src/controller/settings/transitions.rs`](src/controller/settings/transitions.rs) | Changes a transition's kind, time or direction, for Edit and Settings → Deck alike, and turns a slide's own on or off. |
| [`src/controller/settings/ui_theme.rs`](src/controller/settings/ui_theme.rs) | The colors of the window. |
| [`src/controller/settings/uninstalling.rs`](src/controller/settings/uninstalling.rs) | Uninstall OpenPresenter…: asks whether to keep the library, settings and logs, then quits and leaves the removing to a helper. |
| [`src/controller/settings/updates/mod.rs`](src/controller/settings/updates/mod.rs) | Checks for updates, and shows what was found. |
| [`src/controller/settings/updates/installing.rs`](src/controller/settings/updates/installing.rs) | Downloads and installs an update. |
| [`src/controller/settings/updates/settings.rs`](src/controller/settings/updates/settings.rs) | The update switches. |
| [`src/controller/settings/updates/state.rs`](src/controller/settings/updates/state.rs) | What is known about an update. |

## `src/controller/show/`

The Show tab: the slides, what is live, and changing slides there.

| File | What it does |
|---|---|
| [`src/controller/show/grid.rs`](src/controller/show/grid.rs) | Fills the slide grid. |
| [`src/controller/show/live.rs`](src/controller/show/live.rs) | Goes to slides, and tells the output engine about changes. |
| [`src/controller/show/labels.rs`](src/controller/show/labels.rs) | The section labels on slides, such as Verse 1. |
| [`src/controller/show/recent_labels.rs`](src/controller/show/recent_labels.rs) | Remembers the last labels, for Set Label. |
| [`src/controller/show/drops.rs`](src/controller/show/drops.rs) | Puts files that are dropped on a slide into it. |
| [`src/controller/show/slides/mod.rs`](src/controller/show/slides/mod.rs) | The start of changing slides: how they are numbered. |
| [`src/controller/show/slides/selection.rs`](src/controller/show/slides/selection.rs) | Selects slides. |
| [`src/controller/show/slides/changes.rs`](src/controller/show/slides/changes.rs) | Adds, disables, moves and deletes slides. |
| [`src/controller/show/slides/clipboard.rs`](src/controller/show/slides/clipboard.rs) | Cut, Copy, Paste and Duplicate, for slides and elements. |
| [`src/controller/show/slides/undo.rs`](src/controller/show/slides/undo.rs) | Undo and Redo, and saving a presentation from the library. |

## `ui/`

How the window looks, written in Slint. These files only lay things out and report clicks. What they show comes from the controller.

| File | What it does |
|---|---|
| [`ui/app.slint`](ui/app.slint) | The window: its menus, the screen that is open, and the dialogs over it. |
| [`ui/mirroring/connect.slint`](ui/mirroring/connect.slint) | Connection → Mirror OpenPresenter Instance…: the master's address, the pairing code and password; whether this OpenPresenter is a mirror or has mirrors, and the others' faces. |
| [`ui/mirroring/people.slint`](ui/mirroring/people.slint) | The others editing: overlapping circles in their colors with their initials, in the top bar and on slides. |
| [`ui/images/`](ui/images/) | The two small patterns used as backgrounds. |

## `ui/window/`

What belongs to the whole window.

| File | What it does |
|---|---|
| [`ui/window/top_bar.slint`](ui/window/top_bar.slint) | The bar at the top: the tabs (fewer on a mirror), the playlist's name (the master's address on a mirror), the others' faces, the displays, and a bar each for videos converting and Bibles downloading. |
| [`ui/window/navigation.slint`](ui/window/navigation.slint) | Which screen is open, and which tab in it. |
| [`ui/window/submenus.slint`](ui/window/submenus.slint) | What is chosen in the menus inside the File menu. |
| [`ui/window/dialogs.slint`](ui/window/dialogs.slint) | The dialogs over the window, one at a time, and the toasts. |
| [`ui/window/toasts.slint`](ui/window/toasts.slint) | Short news in the top right corner, each with an X. |
| [`ui/window/actions.slint`](ui/window/actions.slint) | Actions for the whole app, mostly from the menus. |
| [`ui/window/status.slint`](ui/window/status.slint) | The link to the output engine, the number of displays, videos being converted and Bibles downloading. |

## `ui/theme/`

The look that everything shares.

| File | What it does |
|---|---|
| [`ui/theme/theme.slint`](ui/theme/theme.slint) | The colors, the font, the background and the panels. |
| [`ui/theme/sizes.slint`](ui/theme/sizes.slint) | How wide the side panels are, and the handle that resizes them. |

## `ui/controls/`

The buttons and fields used on every screen.

| File | What it does |
|---|---|
| [`ui/controls/buttons.slint`](ui/controls/buttons.slint) | Buttons, with words or with icons. |
| [`ui/controls/check_box.slint`](ui/controls/check_box.slint) | The checkbox. |
| [`ui/controls/choices.slint`](ui/controls/choices.slint) | Boxed switches, sidebar entries and section titles. |
| [`ui/controls/color_field.slint`](ui/controls/color_field.slint) | A color, as a swatch and as a code. |
| [`ui/controls/color_picker.slint`](ui/controls/color_picker.slint) | The color picker. |
| [`ui/controls/color_square.slint`](ui/controls/color_square.slint) | The square and the bar of hues a color is picked with. |
| [`ui/controls/drop_down.slint`](ui/controls/drop_down.slint) | The drop-down. |
| [`ui/controls/fields.slint`](ui/controls/fields.slint) | Small fields for a label or a number. |
| [`ui/controls/progress_bar.slint`](ui/controls/progress_bar.slint) | The progress bar. |
| [`ui/controls/slider.slint`](ui/controls/slider.slint) | The slider. |
| [`ui/controls/text_field.slint`](ui/controls/text_field.slint) | The text field, with its right-click menu. |
| [`ui/controls/text_box.slint`](ui/controls/text_box.slint) | A box for many lines of text. |

## `ui/dialogs/`

The questions that appear over the window.

| File | What it does |
|---|---|
| [`ui/dialogs/dialog.slint`](ui/dialogs/dialog.slint) | The frame every dialog is in. |
| [`ui/dialogs/category.slint`](ui/dialogs/category.slint) | Choose a category. |
| [`ui/dialogs/confirm.slint`](ui/dialogs/confirm.slint) | Are you sure? |
| [`ui/dialogs/conflict.slint`](ui/dialogs/conflict.slint) | The title is already in the library. |
| [`ui/dialogs/name.slint`](ui/dialogs/name.slint) | Type a name. |
| [`ui/dialogs/progress.slint`](ui/dialogs/progress.slint) | The library is being copied. |
| [`ui/dialogs/restore.slint`](ui/dialogs/restore.slint) | Choose a backup to restore. |
| [`ui/dialogs/stored_media.slint`](ui/dialogs/stored_media.slint) | Choose a stored picture, video or sound (tiles three in a row, or names, with a search box), or import one from the computer's files. |
| [`ui/dialogs/theme.slint`](ui/dialogs/theme.slint) | Choose a theme. |
| [`ui/dialogs/update.slint`](ui/dialogs/update.slint) | An update was found, and how far it is. |
| [`ui/dialogs/message.slint`](ui/dialogs/message.slint) | A message on Linux: over the window, or in its own window before it opens. |

## `ui/show/`

The Show tab.

| File | What it does |
|---|---|
| [`ui/show/show_tab.slint`](ui/show/show_tab.slint) | The whole tab: the sidebar, the slides and the output side by side. |
| [`ui/show/show.slint`](ui/show/show.slint) | What the tab shows, and what is done on it. |
| [`ui/show/sidebar.slint`](ui/show/sidebar.slint) | The sidebar on the left, with its three tabs (two on a mirror). |
| [`ui/show/slide_grid.slint`](ui/show/slide_grid.slint) | The slides of every presentation in the playlist. |
| [`ui/show/slides.slint`](ui/show/slides.slint) | One slide's picture and menu, also used by the editor. |
| [`ui/show/item_headings.slint`](ui/show/item_headings.slint) | The headings over each presentation, and the dividers. |
| [`ui/show/deck_bar.slint`](ui/show/deck_bar.slint) | The bar over the slides while a library presentation is open. |
| [`ui/show/output_panel.slint`](ui/show/output_panel.slint) | The panel on the right: the output and the quick menu (none on a mirror). |
| [`ui/show/new_label.slint`](ui/show/new_label.slint) | The New Label pop-out, and the labels used last. |
| [`ui/show/output_preview.slint`](ui/show/output_preview.slint) | The picture of a display's output. |
| [`ui/show/pop_out_button.slint`](ui/show/pop_out_button.slint) | The button over that picture that opens a pop-out preview window. |
| [`ui/show/live_media.slint`](ui/show/live_media.slint) | The play button, bar and times under it. |
| [`ui/show/quick_menu.slint`](ui/show/quick_menu.slint) | The props under it, and grid or list for the macros and props. |
| [`ui/show/timers.slint`](ui/show/timers.slint) | The timers under it: each with its time, Start / Stop and Reset, and + for a new one. |
| [`ui/show/timer_dialog.slint`](ui/show/timer_dialog.slint) | The window that makes or changes a timer. |
| [`ui/show/live_keys.slint`](ui/show/live_keys.slint) | The keys that run the show. |

## `ui/playlist/`

The sidebar's Playlist and Reflow tabs.

| File | What it does |
|---|---|
| [`ui/playlist/playlist.slint`](ui/playlist/playlist.slint) | What the Playlist tab shows, and what is done on it. |
| [`ui/playlist/playlist_tab.slint`](ui/playlist/playlist_tab.slint) | The Playlist tab. |
| [`ui/playlist/rename_field.slint`](ui/playlist/rename_field.slint) | Renames an entry in its place. |
| [`ui/playlist/divider_picker.slint`](ui/playlist/divider_picker.slint) | Picks a divider's color. |
| [`ui/playlist/reflow.slint`](ui/playlist/reflow.slint) | What the Reflow tab shows, and what is done on it. |
| [`ui/playlist/reflow_tab.slint`](ui/playlist/reflow_tab.slint) | The Reflow tab. |
| [`ui/playlist/reflow_field.slint`](ui/playlist/reflow_field.slint) | One row of it, which is typed in right there. |

## `ui/library/`

The sidebar's Library tab.

| File | What it does |
|---|---|
| [`ui/library/library.slint`](ui/library/library.slint) | What the library shows, and what is done in it. |
| [`ui/library/library_tab.slint`](ui/library/library_tab.slint) | The tab: search, categories and the presentations. |
| [`ui/library/adding.slint`](ui/library/adding.slint) | The + menu's pop-ups: what to import, and pasting lyrics. |
| [`ui/library/verses_dialog.slint`](ui/library/verses_dialog.slint) | Bible Verses: a translation, a search, and the verses to import. |

## `ui/files/`

The File menu's work.

| File | What it does |
|---|---|
| [`ui/files/files.slint`](ui/files/files.slint) | The actions of the File menu. |
| [`ui/files/importing.slint`](ui/files/importing.slint) | The notice while files are imported. |

## `ui/editor/`

The slide editor, on the Edit and Overlays tabs.

| File | What it does |
|---|---|
| [`ui/editor/slide_editor.slint`](ui/editor/slide_editor.slint) | The whole editor: the list, the slide and the toolbar. |
| [`ui/editor/state.slint`](ui/editor/state.slint) | What the editor shows, and what is done in it. |
| [`ui/editor/config_state.slint`](ui/editor/config_state.slint) | What the Config section shows of the selected element, and what is done in it. |
| [`ui/editor/looks.slint`](ui/editor/looks.slint) | What the toolbar shows about gradients, letter outlines, shadows and lines, and what is done to them. |
| [`ui/editor/types.slint`](ui/editor/types.slint) | What the editor is told about a slide and its elements. |
| [`ui/editor/slide_list.slint`](ui/editor/slide_list.slint) | The slides at the left of the Edit tab. |
| [`ui/editor/overlays_sidebar.slint`](ui/editor/overlays_sidebar.slint) | The props, themes and screens at the left of the Overlays tab. |

## `ui/editor/canvas/`

The slide in the middle of the editor.

| File | What it does |
|---|---|
| [`ui/editor/canvas/canvas.slint`](ui/editor/canvas/canvas.slint) | The space around the slide, the editor's keys and the selection box. |
| [`ui/editor/canvas/slide.slint`](ui/editor/canvas/slide.slint) | The slide with its elements and guides. |
| [`ui/editor/canvas/element_box.slint`](ui/editor/canvas/element_box.slint) | One element: its outline, and double-clicking it. |
| [`ui/editor/canvas/element_touch.slint`](ui/editor/canvas/element_touch.slint) | Selecting and dragging an element. |
| [`ui/editor/canvas/line.slint`](ui/editor/canvas/line.slint) | A line: clicking it where it is, and its points. |
| [`ui/editor/canvas/element_handles.slint`](ui/editor/canvas/element_handles.slint) | All the handles of the selected element. |
| [`ui/editor/canvas/handles.slint`](ui/editor/canvas/handles.slint) | One handle: for size, for cropping or for turning. |
| [`ui/editor/canvas/typing.slint`](ui/editor/canvas/typing.slint) | Typing on the slide: the caret, the selection and the keys. |

## `ui/editor/toolbar/`

The settings at the right of the editor.

| File | What it does |
|---|---|
| [`ui/editor/toolbar/toolbar.slint`](ui/editor/toolbar/toolbar.slint) | The toolbar, with its Slides and Elements tabs. |
| [`ui/editor/toolbar/slides_tab.slint`](ui/editor/toolbar/slides_tab.slint) | The Slides tab: the deck's name, size and song details, and the edited slide's label, transition and actions. |
| [`ui/editor/toolbar/elements_tab.slint`](ui/editor/toolbar/elements_tab.slint) | The Elements tab: only the sections that fit what is selected. |
| [`ui/editor/toolbar/sections.slint`](ui/editor/toolbar/sections.slint) | The frame and rows every section is made of. |
| [`ui/editor/toolbar/buttons.slint`](ui/editor/toolbar/buttons.slint) | Small picture buttons for alignment, layers and locking. |
| [`ui/editor/toolbar/add_element.slint`](ui/editor/toolbar/add_element.slint) | The Add Element button and its pop-out. |
| [`ui/editor/toolbar/element_icon.slint`](ui/editor/toolbar/element_icon.slint) | The symbols of the elements. |
| [`ui/editor/toolbar/element_list.slint`](ui/editor/toolbar/element_list.slint) | The list of elements, front first. |
| [`ui/editor/toolbar/slide_label.slint`](ui/editor/toolbar/slide_label.slint) | The slide's section label. |
| [`ui/editor/toolbar/transition.slint`](ui/editor/toolbar/transition.slint) | The deck's transition, and the slide's own when it overrides it. |
| [`ui/editor/toolbar/slide_actions.slint`](ui/editor/toolbar/slide_actions.slint) | The slide's actions: + Add Trigger and its pop-out, and the list of triggers. |
| [`ui/editor/toolbar/text.slint`](ui/editor/toolbar/text.slint) | The settings of a text box. |
| [`ui/editor/toolbar/text_effects.slint`](ui/editor/toolbar/text_effects.slint) | The outline and shadow of letters. |
| [`ui/editor/toolbar/font_pickers.slint`](ui/editor/toolbar/font_pickers.slint) | Chooses a font and its weight. |
| [`ui/editor/toolbar/appearance.slint`](ui/editor/toolbar/appearance.slint) | Background and outline. |
| [`ui/editor/toolbar/arrange.slint`](ui/editor/toolbar/arrange.slint) | Layer, angle, size and crop. |
| [`ui/editor/toolbar/media.slint`](ui/editor/toolbar/media.slint) | The settings of a video or sound. |
| [`ui/editor/toolbar/live_input.slint`](ui/editor/toolbar/live_input.slint) | The settings of a Live Input. |
| [`ui/editor/toolbar/design.slint`](ui/editor/toolbar/design.slint) | The name, size and transition of a prop, theme or screen, and what a screen hides. |
| [`ui/editor/toolbar/hidden_classes.slint`](ui/editor/toolbar/hidden_classes.slint) | The classes a screen hides: add by name, delete from the list. |
| [`ui/editor/toolbar/config.slint`](ui/editor/toolbar/config.slint) | CONFIG at the bottom of every element: its class, what a text box shows, and a theme box's imported text. |
| [`ui/editor/toolbar/zone_picker.slint`](ui/editor/toolbar/zone_picker.slint) | Chooses a text box's time zone, with a search box. |

## `ui/macros/`

The Macros tab, and the pinned macros on the Show tab.

| File | What it does |
|---|---|
| [`ui/macros/macros_tab.slint`](ui/macros/macros_tab.slint) | The whole tab, and the canvas that pans and zooms. |
| [`ui/macros/state.slint`](ui/macros/state.slint) | What the tab shows, and what is done on it. |
| [`ui/macros/list.slint`](ui/macros/list.slint) | The list of macros. |
| [`ui/macros/palette.slint`](ui/macros/palette.slint) | The blocks to drag out, with their menus. |
| [`ui/macros/block.slint`](ui/macros/block.slint) | One block. |
| [`ui/macros/block_copy.slint`](ui/macros/block_copy.slint) | A block drawn again from its data: a selected outline, or one being dragged. |
| [`ui/macros/slots.slint`](ui/macros/slots.slint) | The places in a block that take a value or another block. |
| [`ui/macros/place.slint`](ui/macros/place.slint) | One place in a block, drawn as what it holds. |
| [`ui/macros/name_oval.slint`](ui/macros/name_oval.slint) | A set block's variable: its kind menu, and its name to rename or drag out. |
| [`ui/macros/tooltips.slint`](ui/macros/tooltips.slint) | What each block does, for its tooltip. |
| [`ui/macros/block_menus.slint`](ui/macros/block_menus.slint) | The menus of those values, on the canvas and in the palette. |
| [`ui/macros/canvas_keys.slint`](ui/macros/canvas_keys.slint) | The keys that work on selected blocks. |
| [`ui/macros/zoom_buttons.slint`](ui/macros/zoom_buttons.slint) | Round buttons over the canvas: zoom, center, run, and hide or show the sidebars. |
| [`ui/macros/dialog.slint`](ui/macros/dialog.slint) | Names a macro and chooses its symbol. |
| [`ui/macros/symbols.slint`](ui/macros/symbols.slint) | The symbols. |
| [`ui/macros/pinned.slint`](ui/macros/pinned.slint) | The pinned macros, beside the slides. |

## `ui/playback/`

The Playback window, where a video's start, end and skips are chosen.

| File | What it does |
|---|---|
| [`ui/playback/playback.slint`](ui/playback/playback.slint) | The window, with the video and everything under it. |
| [`ui/playback/timebar.slint`](ui/playback/timebar.slint) | The timebar with its handles and skips. |
| [`ui/playback/controls.slint`](ui/playback/controls.slint) | The time fields and buttons. |

## `ui/displays/`

The displays, as data and as questions.

| File | What it does |
|---|---|
| [`ui/displays/displays.slint`](ui/displays/displays.slint) | The displays that are used, and what is done with them. |
| [`ui/displays/dialogs.slint`](ui/displays/dialogs.slint) | Adding a display, keeping it after trying it, and editing its name and screen. |
| [`ui/displays/outputs.slint`](ui/displays/outputs.slint) | The edit dialog's outputs: a picture of the split, its buttons, and each output's name, screen and On. |

## `ui/settings/`

The Settings tab, one file for each page or section.

| File | What it does |
|---|---|
| [`ui/settings/settings_tab.slint`](ui/settings/settings_tab.slint) | The sidebar, and the page that is open. |
| [`ui/settings/search.slint`](ui/settings/search.slint) | The search bar and its results, and `Findable`, which marks a setting to go to. |
| [`ui/settings/configuration.slint`](ui/settings/configuration.slint) | The Configuration page, which holds most sections below. |
| [`ui/settings/connections.slint`](ui/settings/connections.slint) | The Connections page: displays, networking and remote control, with the sidebar's jumps. |
| [`ui/settings/displays.slint`](ui/settings/displays.slint) | The Displays section, its displays in a box that scrolls. |
| [`ui/settings/network.slint`](ui/settings/network.slint) | The Networking section, and what it and Remote Control show and send. |
| [`ui/settings/web_remote.slint`](ui/settings/web_remote.slint) | The Web Remote, under Networking: hosting it, its update switches, its version and size, Download or Check for Updates, and Delete. |
| [`ui/settings/remote.slint`](ui/settings/remote.slint) | The Remote Control section: its switches, the password and the paired devices. |
| [`ui/settings/mirroring.slint`](ui/settings/mirroring.slint) | The Mirroring section: this person's name and color, the switches, the password and the paired mirrors. |
| [`ui/settings/device_list.slint`](ui/settings/device_list.slint) | Devices pairing and paired, in a box that scrolls: Remote Control's and Mirroring's. |
| [`ui/settings/hotkeys.slint`](ui/settings/hotkeys.slint) | The Hotkeys page. |
| [`ui/settings/credits.slint`](ui/settings/credits.slint) | The Credits page. |
| [`ui/settings/commands.slint`](ui/settings/commands.slint) | The commands and their keys, for every screen. |
| [`ui/settings/audio.slint`](ui/settings/audio.slint) | Sound devices. |
| [`ui/settings/media.slint`](ui/settings/media.slint) | Settings → Media: the video settings, then the Images, Videos, Sounds, Fonts and Scripture folders, each with Open and Purge, then the YouVersion API key with Get a Key…, and Free Bible API's Download Translation…. |
| [`ui/settings/translation_dialog.slint`](ui/settings/translation_dialog.slint) | Download Translation: the Bible translations on offer, with a search. |
| [`ui/settings/video.slint`](ui/settings/video.slint) | Converting videos, their largest size, and the video decoder (in Media). |
| [`ui/settings/deck.slint`](ui/settings/deck.slint) | What new presentations start with. |
| [`ui/settings/slide_sizes.slint`](ui/settings/slide_sizes.slint) | The Aspect ratio menus' sizes, and the list of custom ones. |
| [`ui/settings/new_ratio_dialog.slint`](ui/settings/new_ratio_dialog.slint) | Create New Ratio: a custom aspect ratio by ratio, resolution or output. |
| [`ui/settings/library.slint`](ui/settings/library.slint) | Categories, and moving a library. |
| [`ui/settings/backups.slint`](ui/settings/backups.slint) | Backups of the library, in the same section. |
| [`ui/settings/saving.slint`](ui/settings/saving.slint) | Autosaving. |
| [`ui/settings/timers.slint`](ui/settings/timers.slint) | The timers, to make, change and delete them. |
| [`ui/settings/user_interface.slint`](ui/settings/user_interface.slint) | The window's colors, and grid or list for the quick menu's macros and props. |
| [`ui/settings/maintenance.slint`](ui/settings/maintenance.slint) | The Maintenance section: Updates, Developer, and Uninstall OpenPresenter…. |
| [`ui/settings/updates.slint`](ui/settings/updates.slint) | Looking for updates (in Maintenance). |
| [`ui/settings/developer.slint`](ui/settings/developer.slint) | Logs (in Maintenance). |

Each `mod.rs` that isn't listed only names the files in its folder.

## `tests/`

The tests, kept apart from the code. `tests/unit/` has the same folders as `src/`, with one file of tests for each file that has any. `tests/unit/ui/` clicks and types in the real window files without opening a window.

## Beside the folders

| File | What it does |
|---|---|
| [`build.rs`](build.rs) | Turns the Slint files into Rust while building, and gives the Windows program its icon. |
| [`Cargo.toml`](Cargo.toml) | The app's name and the crates it uses. |
