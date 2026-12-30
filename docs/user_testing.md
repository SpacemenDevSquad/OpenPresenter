# User testing before a full release

Hand checks on each system, from the installed app (not a developer build). Tick each column (✓, or ✗ and report it). Tests marked *(macOS)*, *(Windows)* or *(Linux)* apply to that system only. Use at least two displays (the computer's screen plus a projector or TV).

**A pre-release** needs CI passing and its changes tried on at least one system. **A full release** needs every row below ticked on every system (macOS Apple Silicon and Intel, Windows, Linux on X11 and Wayland), the speed budgets in `CLAUDE.md` met on the reference hardware, and, for 1.0, a volunteer installing it and running a service with no help.

## Install

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Download page offers this computer's installer | | | |
| Download checksum matches `SHA256SUMS.txt` | | | |
| *(macOS)* Apple Silicon `.dmg` opens with its icon, background and arrow | | – | – |
| *(macOS)* Intel `.dmg` installs and runs on an Intel Mac | | – | – |
| *(macOS)* Dragging to Applications installs it; it opens with no "damaged" or "unidentified developer" warning | | – | – |
| *(macOS)* Runs on macOS 10.15 (Intel) and 11 (Apple Silicon) | | – | – |
| *(Windows)* Setup installs; Start menu entry starts it | – | | – |
| *(Windows)* Uninstall removes it | – | | – |
| *(Linux)* AppImage runs after `chmod +x` | – | – | |
| App name and logo in the menu bar / taskbar / Dock | | | |
| A pre-release library is set aside; the app starts with an empty library | | | |

## Start and quit

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Starts in about a second | | | |
| Output engine starts with it (green dot and the number of displays) | | | |
| Text in the window is in the same font as on the other systems; every screen fits at the smallest window size | | | |
| Idle: near-zero CPU in Activity Monitor / Task Manager | | | |
| Quit closes the output windows too | | | |
| Unsaved playlist asks before quitting | | | |
| Messages show the logo; warnings and errors a yellow triangle with the logo at its corner | | | |
| *(Windows, Linux)* Messages follow the UI theme (Violet, Dark, Orange); Return picks the right-hand button, Esc the left-hand one | – | | |
| *(Linux)* The missing-library question at startup shows in its own window | – | – | |
| Open, Save and Choose Folder dialogs open, filter by type and return the chosen file (Linux: on GNOME and KDE) | | | |
| Reopens the last playlist at the next start | | | |
| *(macOS)* The window's three buttons are centered in the top bar from the start, and after resizing, renaming the playlist and leaving full screen |
| *(macOS)* In full screen the top bar's tabs are all the way left; leaving it (green button, Window menu or Esc) puts them beside the three buttons again | | – | – |
| Esc leaves full screen from every tab; with something selected or typed in, it ends that first | | | | | – | – |
| *(macOS)* Dragging the top bar's empty parts moves the window; a double-click zooms it; a click does nothing; every button in the bar still clicks | | – | – |
| The opened playlist's name is at the top of the playlist, and changes with Save As | | | |
| Text on every screen is easy to read over the blue and violet background | | | |
| Props on Show (list and grid): a click shows one on every display and lights it up; another click takes it off; a macro's prop lights up too | | | |
| The slider on Show stops at 2, 3, 4 and 5 slides in a row, and they fill it; kept at the next start | | | |
| After using that slider, the arrow keys move through slides again | | | |
| Icons and slide outlines stay steady while the window is resized (no flashing), also in Playback | | | |
| Sidebars resize by dragging, and keep their width at the next start | | | |
| Starting it again while it runs brings the window forward (no second window) | | | |
| An output engine of another version left running (force quit the window, install another build, open it) is replaced within a few seconds; no high CPU | | | |

## Displays and output

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Add a display: red ring, 15-second confirmation, reverts if not confirmed | | | |
| Output covers the whole display, above the menu bar / taskbar | | | |
| Several displays show the same slide in sync | | | |
| A 120 Hz and a 60 Hz display: with `--debug`, a fade runs at about 120 fps on one and 60 on the other | | | |
| Unplugging and replugging a display restores it | | | |
| Displays are remembered at the next start | | | |
| Settings → Displays: a display's pencil opens Edit, to rename it and choose its screen (Save keeps both, Cancel neither); its trash removes it | | | |
| Screen (look) per display: confidence screen shows its own view | | | |
| Overlays → Screens: Hide slide content by type leaves out live inputs only with Live input ticked; Hide slide content by class: add a class (Enter or Add), the slide's elements of that class leave the display while the rest shows; delete it and they return; the list scrolls in its box | | | |
| Screen saver and sleep stay off during a show | | | |
| ✕ on an output window removes that display | | | |

## Running a service

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Click a slide: it goes live; live indicator shows | | | |
| Next / Previous keys; the grid follows the live slide | | | |
| Disabled slides are skipped | | | |
| Each transition and direction on the output; None cuts | | | |
| Clicking quickly through slides: each transition ends at once and the next starts, without glitches | | | |
| Editing the live slide changes it on screen at once, with no transition | | | |
| Clear text, clear all, black | | | |
| Props on and off over the live slide | | | |
| A prop with each transition (Fade, Card, Wipe, Push, Confetti; each direction): comes on that way, goes off the same way backwards; None cuts; taking it off halfway turns it back from there | | | |
| Whole service by keyboard only | | | |
| Command keys changed in Settings → Hotkeys work | | | |
| Macro hotkeys work while another app is in front | | | |
| Output keeps showing if the operator is force-quit; reopened operator takes over | | | |

## Playlists and files

| Test | macOS | Windows | Linux |
|---|---|---|---|
| New, save, open, Save As (`.opp`) | | | |
| Autosave writes the file (Settings → Saving) | | | |
| Enter on a deck or divider: its row darkens and the name is typed over; Enter or a click elsewhere keeps it, Esc doesn't | | | |
| Playlist tab: + New Deck, + New Divider, rename, delete, click to scroll | | | |
| Divider text | | | |
| Divider color: Change Color… opens a small picker; the divider changes while dragging, typing or pasting a hex code; a click outside closes it; one undo takes it back | | | |
| Undo / redo in the playlist and in an opened deck | | | |
| Export Playlist → Bundle (`.opb`), open it on another computer with its media | | | |
| `.opp`, `.opb`, `.oplib`, `.opd`, `.opm` files show their own icons | | | |
| Double-click `.opp` / `.opb` with the app closed: opens it | | | |
| Double-click `.opp` with the app open: opens in the running window | | | |
| Double-click `.opd` / `.oplib`: imported into the library | | | |
| Double-click `.opm`: added to the macros, the Macros tab opens on it | | | |
| *(Linux)* File icons and double-click work with AppImageLauncher | – | – | |

## Library

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Library tab + → Blank makes "Untitled" in the viewed category and opens it | | | |
| Library tab + → Import…: each of the five opens its file chooser | | | |
| Library tab + → Paste Lyrics…: paste with the keys and with a right-click; long lyrics scroll; a click beside the window keeps it open; Add makes a deck with slides and labels | | | |
| Search titles and lyrics as you type | | | |
| Category filter; add, rename (pencil) and delete (bin) categories in Settings (adding one that exists, any capitals, says so), in a box as wide as the timers' that scrolls, with thin lines between rows | | | |
| Open a deck, edit it, edits saved to the library | | | |
| Rename, duplicate, change category, delete a deck | | | |
| Add a playlist deck to the library; same title asks Overwrite / Keep both / Skip | | | |
| Export / import a deck (`.opd`) | | | |
| Export / import / clear the library (`.oplib`) | | | |
| Settings → Library → Choose Folder: after asking, the library and its videos move there and OpenPresenter reopens on its own; Reset to Default moves it back | | | |
| Choose Folder with a library already in it: Use That Library, Replace It (the old one is kept beside it) and Cancel each do that | | | |
| With the library on a USB drive, starting without the drive asks what to do; Try Again works once it is plugged in | | | |
| *(Linux)* The AppImage reopens on its own after the library moved | – | – | |
| Settings → Library → Backups: off at first; Every 30 Minutes makes one at once, and "Last backup" shows it; nothing in the window stutters meanwhile | | | |
| Back up When Quitting: a pop-up shows it, Skip quits at once, and OpenPresenter then closes | | | |
| Back Up Now with backups off: "Backing up…", then "Last backup" shows the time. Again at once: "No changes since the last backup" | | | |
| Restore Backup…: after reopening, decks, videos, macros and displays are as they were then; the library from before it is in the list | | | |
| Restore Backup… with a damaged backup (a copy cut in half) or one from an earlier build: a message says why, OpenPresenter keeps running, and the library is unchanged | | | |
| Drop an `.oplib` on the window: imported | | | |

## Imports

| Test | macOS | Windows | Linux |
|---|---|---|---|
| ProPresenter 7 `.pro` song: text, styling, labels, CCLI | | | |
| ProPresenter song with a text shadow, letter outline, line spacing and a gradient looks as it did there | | | |
| ProPresenter library folder | | | |
| ProPresenter playlist (`.proplaylist`) | | | |
| Lyrics text / SongSelect `.txt`, with an import theme | | | |
| PowerPoint `.pptx` with PowerPoint | | | |
| PowerPoint `.pptx` with LibreOffice | | | |
| Drag and drop each of the above onto the window | | | |

## Editing slides

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Edit and Overlays with nothing open, window made narrow: "Nothing to edit yet" wraps and stays between the sidebars | | | |
| Add text box, rectangle, circle, triangle, star, heart, line | | | |
| Type on the slide; style selected characters (font, size, bold, italic, underline, color) | | | |
| Select characters and click x², then x₂: they get small and sit above, then below the line; click again to put them back | | | |
| Underline or strike through text with raised and lowered parts: each part's line sits at its own level and size | | | |
| Typing with only a caret, click I (or U, S, x², x₂): the text already there stays; what you type next is styled. Click it again and type: back to plain. Move the caret first and nothing changes | | | |
| Double-click a text box: typing starts with that word selected; a third click selects the line | | | |
| While typing: click, double-click, triple-click and drag each work the first time | | | |
| A slightly shaky double-click doesn't move the text box | | | |
| Autosize with min / max | | | |
| Bundled fonts and the computer's fonts in the font list | | | |
| Move, resize, rotate; snapping and guide lines; ⌘/Ctrl turns snapping off | | | |
| Select several; move and restyle together | | | |
| Element list: select, reorder, hide (eye) | | | |
| Fill, outline styles, corner radius, color picker (with opacity), hex codes | | | |
| Text shadow (color, gradient, blur, distance, angle), letter outline and line spacing: on the slide, while dragging and turning the box, and on a display | | | |
| Line: click to add a point, drag it to curve the line; drag the ends (Shift: 15° steps) and the whole line; arrowheads, dashes and dots keep their look while dragging; the same on a display | | | |
| Line points: the selected one is violet (gray or orange in the other themes); ⌘/Ctrl-click selects several; drag, arrow keys, the delete keys and the toolbar's Delete button act on them; Esc unselects | | | |
| + Add Element: the pop-out closes when an element is picked or on a click beside it | | | |
| + Add Element → Image / Video / Audio: stored ones are listed (pictures and videos as tiles with names, 3 in a row, 9 showing; sounds as names); one goes on the slide; Import from Files… opens the file dialog; with none stored, the file dialog opens at once | | | |
| In that dialog, typing searches at once: only names with every word typed show; "Nothing found" when none match; the chosen one is the one clicked | | | |
| A picture added from a file shows its file name there; the same picture added again under another name keeps the first | | | |
| Elements behind a slanted line can be clicked beside it | | | |
| Gradient in the color pop-out of each shape and a text box: second color, angle, see-through colors; the same on a display | | | |
| Copy, paste, duplicate elements and slides | | | |
| Reorder slides by dragging (grid and editor list) | | | |
| Slide labels and colors | | | |
| *(Linux)* Arrow keys change slides right after Set Label, Open Recent and an import, without a click first | – | – | |
| Right-click → Set Label lists the last 10 labels with a square of their color; a click sets one on every selected slide (Show, Edit, Reflow) | | | |
| Reflow: only slides with a label have a colored line at their left | | | |
| New Label…: the pop-out opens by the slide; Enter or Add Label adds it; Escape or a click outside doesn't | | | |
| The recent labels are there after a restart; importing a song doesn't change them | | | |
| Reflow tab edits text of every slide | | | |
| Reflow shows the playlist's dividers; slide numbers start over in each deck there, on Show and in Edit | | | |
| Reflow: ⋯ beside Slide 1, Slide 2… has the same menu as a right-click on the slide, and acts on that slide | | | |
| Text fields: select, copy, paste, undo, long text scrolls, right-click menu | | | |
| Drop-downs (Settings, Library, Edit) open, choose with a click or the arrow keys, and close | | | |
| Reflow: Insert and Delete Slide Break, and the text size slider (kept at the next start) | | | |
| Aspect ratio and transition per deck; black bars on other screen shapes | | | |
| Create New Ratio → Output: pointing at a display or output in the list rings it in red (just its part, for a split display's output) over the slide it shows; the chosen one stays ringed; Ratio, Cancel or Create take the ring away | | | |
| Settings → Deck → Custom aspect ratios, below the transition defaults: Create New Ratio opens a dialog; Ratio 16 : 8 makes 2:1, Resolution 1920 × 1200 makes 1.6:1, Output takes a display's shape; 5 : 1 or empty fields say so in the dialog, and a shape already there names it; they list with lines between, in a box like the timers', and show in Edit → Deck's, the Overlays' and Settings' Aspect ratio menus; a deck on one fills a display of that shape; deleting one leaves its decks' size alone (the menu shows blank) | | | |
| Edit → Slides: Time shows for all but None, Direction only for Card, Wipe, Block and Push | | | |
| Confetti: the old slide breaks into pieces that tumble and fall away, the new one behind; smooth at 60 fps | | | |
| Edit → Slides → Deck Options: typing a Name renames the deck (in the playlist, or the library deck); empty keeps the old name | | | |
| Settings → Deck: a new deck starts with the chosen transition, time and direction; Time's arrows step by 0.1 s | | | |
| Edit → Slides → Transition: ticking Override shows the slide's own settings; it plays into that slide, forward and back; clearing it goes back to the deck's | | | |
| Song details (author, copyright, CCLI) | | | |
| Edit → Slides → Slide Actions: + Add Trigger lists the library's macros, props and timers; each added one shows in the box with Show/Hide or Start/Stop/Reset; the trash removes it; undo brings it back | | | |
| A slide with actions shows the macros symbol in its top left corner, in Show and in Edit's slide list, with the disabled eye beside it; removing the last action takes it away | | | |
| A slide with a macro, a prop (Show) and a timer (Start): taking it live runs all three; clicking it again does nothing; going to another slide and back runs them again; a duplicated slide runs them too | | | |
| A playlist from another computer with slide actions: its triggers show "(missing)" and going live does nothing; renaming a macro here shows the new name | | | |
| ⌘/Ctrl+Delete deletes; Backspace alone doesn't | | | |

## Pictures, video and sound

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Pictures: PNG, JPEG, GIF, WebP, SVG, HEIC (an iPhone photo, upright) | | | |
| Animated GIF plays on the output | | | |
| Drop a picture / video / sound onto a slide in the Show grid | | | |
| Video converts in the background; plays smoothly live | | | |
| Settings → Media → Video decoder: Hardware plays an H.264 video smoothly with low CPU; Software plays it with more CPU; a video Hardware can't decode (e.g. VP9 on an older Mac) shows "can't play with hardware decoding"; Auto plays everything as before | | | |
| Video loop (seamless), start/end, skips, brightness, volume | | | |
| Looping video background behind lyrics | | | |
| Sound on a slide plays while live; stops when the slide changes | | | |
| A live slide with one video (or one sound): Play/Pause and the bar under the output preview; drag it and the output follows live, then plays on from there (a paused one stays paused); the time doesn't jump to 0:00; at the end, Play starts over. Two videos: no bar | | | |
| Audio Output device and volume; Audio Monitoring in Playback window | | | |
| Crop a picture and a video, by number and by dragging | | | |
| Settings → Media: one section with the video settings first, then Images, Videos, Sounds and Fonts, each with its size, Open … Folder and Purge …; the sidebar's Media jumps to it | | | |
| Settings → Media: Purge Videos… keeps videos the library and the open playlist use; added videos are in the media folder's `videos` folder | | | |
| Sounds: added sounds are in the media folder's `sounds` folder and stay after the playlist using them is closed; Purge Sounds… deletes those the library and the open playlist don't use; a playlist carrying a sound puts it back there when opened | | | |
| A playlist using a font installed on this computer (not bundled, not from macOS): save it, open it on a computer without the font; the slides look the same and the font is in Settings → Media → Open Fonts Folder, and in the editor's font list | | | |
| Settings → Media → Fonts: folder size, Open Fonts Folder; Purge Fonts… keeps fonts the library and the open playlist use | | | |
| Settings → Media → Images: folder size, Open Images Folder; Purge Images… keeps pictures the library and the open playlist use; a playlist closed and opened again still shows its pictures | | | |

## Live Input

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Camera / capture card on a slide; preview in the editor | | | |
| Sound input plays live | | | |
| Display capture | | | |
| *(macOS)* Camera, microphone and screen recording permission prompts appear and work | | – | – |

## Overlays and macros

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Empty parts of a slide show dark squares in Edit and Overlays, never on a display | | | |
| Make a theme, prop and screen in the Overlays tab | | | |
| Select one element of each kind, in Edit and Overlays: Config is the last section, with Class; a text box's sections are Layer, Size, Font, Layout, Letter Outline, Text Shadow, Rotation, Background, Outline, Config; a theme's text box has its import settings in Config | | | |
| A slide's text box set to Next slide shows the next slide's words on the output; a prop's set to Current slide follows the live slide | | | |
| A prop or screen text box set to Song info shows the live song's author, © copyright, CCLI Song # and, once typed in Settings → Deck → CCLI license #, CCLI License #; a deck without details shows nothing; changing the license number updates the output | | | |
| Config → Content → Timer: the box counts with the timer on the output; with Keep counting on, Overtime color turns it that color past zero. Current Time: the time now, in the chosen zone (typing in the menu's search box narrows it; "new york" finds America/New_York), AM/PM or 24HR, seconds ticking when chosen; idle CPU stays near zero without one | | | |
| Give a slide's text box and a prop's a class; a macro's set class text and hide class change them on the output, and a timer in set class text counts on them | | | |
| Screen hides chosen element kinds | | | |
| Overlays → Screens: tick Override slide transitions and pick Push: every slide change and black on displays using that screen pushes, while other displays use the deck's; untick and the deck's returns; props keep their own | | | |
| Macros tab: blocks snap together; save, symbol, pin | | | |
| Right-click a macro → Export Macro…; import it (File → Import Macro…, or drop it): same blocks and symbol, prop/screen/timer/macro choices empty, displays and classes kept, a taken name gets a number | | | |
| Pinned macros run from the Show sidebar | | | |
| Settings → Displays → Edit: Split horizontally and Split vertically grow the picture to 2 × 1, then 2 × 2, up to 4 × 4; Remove column and Remove row shrink it; clicking a box picks that output for its name, screen and On; Shift-click picks a range and ⌘-click (Ctrl) adds or takes out one, and then Screen and On change them all (Screen is blank if theirs differ, and the name is off); unnamed outputs are "Display [Output 2]"; after Save each output (with a splitter, or on one screen) shows its own screen, an output turned off is black, the details say how many outputs, and the outputs show in the live preview's ◀ ▶, props and macro display menus by name | | | |
| Show sidebar preview: pointing at it shows a share button ("Pop-out live preview"); a click opens a window with that display's picture on the aurora, rounded, following fades and videos, at once without resizing; its top row has the display's name (beside the window buttons on macOS) and its size and frame times; changing the UI theme changes it too; it resizes, moves to any screen, and closes with its button or when the display is removed, without freezing the output | | | |
| Macros tab: ▶ under the zoom buttons runs the open macro, not twice at once; drag beside the macro list to resize it, kept after restart; set/hide/show class under Slides, "join" under Logic; the arrows at the canvas's top corners hide each sidebar, leaving only the arrow, and show it again; starting the open macro (▶, its pin or hotkey) makes "When this macro runs" shine green for a second | | | |
| Settings → Library, window narrowed: the library and backup buttons wrap onto more rows, words never squeezed; with no categories, "No categories yet." is centered in its box | | | |
| Settings → User Interface → Theme: Violet, Dark and Orange change every screen and the Playback window at once; kept at the next start | | | |
| Settings' sidebar scrolls in a low window | | | |
| Show → Timers: + makes a timer for a length and one until a time of day (AM/PM); Start, Stop, Start goes on where it stopped; Reset; at zero it stops, or counts on with Keep counting past zero; right-click Edit… / Delete; after restarting, the timers are there, reset | | | |
| Settings → User Interface: a Quick Menu heading over the macros and props choices; no timers choice; macros and props as grid or list still work | | | |
| Macros palette: choose a display, prop, screen, macro or timer in a block on the right, drag it out: it has that choice, and the palette keeps it; the canvas block's menu still changes it | | | |
| Settings → Timers: Create New Timer (above the list) and the pencil open the timer window; a new one is named Timer, or Timer [1] if that is taken; a name another timer has (any capitals) says "Another timer has that name."; the time, pencil and bin are evenly spaced; the bin deletes; thin lines between rows; many timers scroll inside the box; changes show on Show at once | | | |
| If / condition blocks, props, classes, volumes | | | |
| Countdown timer shown on a screen | | | |
| Macros → Timers: a timer block's menu lists the Show tab's timers ("No timers yet" with none); start / stop / reset / add time move the same timer the Show tab shows; "When timer ends" runs when it reaches zero, even started from the Show tab; "is done" / "is running" in an if; a timer in "set class text" counts on screen; no Create timer block | | | |
| Macros → Variables (orange): the palette's set block's kind menu changes it; dragged out, each new one is "my variable", "my variable 2"…; click the name to rename it, every copy follows; drag the name for a copy; a number copy fits forward / wait / repeat / volumes, a text copy only text; "is" takes typed values ("(count) is 3"); "When it changes" runs once per change; values start blank each run | | | |

## Settings

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Settings → Deck defaults used by new decks | | | |
| Typing in Settings' search bar lists matching settings with where they are; clicking one, or Enter for the first, opens its page scrolled to it and highlights it for a moment; × clears the search | | | |
| Settings → Maintenance → Developer: size, Open Logs Folder, Purge Logs, Detailed logs | | | |
| A crash (force-quit) shows the notice at the next start | | | |
| Settings → Credits links open in the browser | | | |
| Settings → Maintenance → Developer: frame times on the displays | | | |
| Tooltips on settings and buttons | | | |
| Menu bar: Import to Library, Edit, Window menu | | | |

## Updates

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Check for updates off by default; Check Now works | | | |
| Offline, Check Now says "Couldn't contact OpenPresenter server." | | | |
| Update Found: Update Now downloads, quits, installs, reopens as the new version | | | |
| The bar fills while downloading, in the theme's colors; moves from side to side while installing | | | |
| Cancel while downloading closes the window; Check Now and Update Now then work again | | | |
| Release Notes opens the page | | | |
| Ignore: no pop-up again this session; Check Now still shows it | | | |
| Automatically install updates: installs at quit; "Updated" notice at next start | | | |
| Include pre-releases off (the default): Check Now never offers one. On: it does | | | |
| Settings → Maintenance → Updates shows the new version afterwards | | | |

## Uninstall

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Settings → Maintenance → Uninstall OpenPresenter… in a developer build says "Not installed" | | | |
| Cancel, or Cancel on "Remove the library too?", changes nothing | | | |
| Keep Them: OpenPresenter and its output engine quit, the app is gone; reinstalled, the library, settings and logs are still there | | | |
| Remove Everything: the app, the settings folder, the logs and any downloaded update are gone | | | |
| Remove Everything with a library in a chosen folder: only OpenPresenter's files there go; the folder stays if anything else is in it | | | |
| Uninstalling with unsaved changes asks about them first; Cancel there changes nothing | | | |

## Scripture

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Settings → Media → Download Translation… lists translations in the computer's language first, then the rest by name; the search narrows them | | | |
| Offline, Download Translation… says "Couldn't contact bible.helloao.org server."; so does a download started before going offline | | | |
| Choosing one closes the pop-up; a bar fills in the top bar; hover shows its name and progress | | | |
| Choosing two more while one downloads: they wait, then download one after another | | | |
| Converting a video at the same time: two bars, no gap when either is gone | | | |
| Downloaded ones say "Downloaded" and can't be chosen again | | | |
| No internet: the pop-up says the list couldn't be fetched | | | |
| Scripture's size grows; Open Scripture Folder shows a .bin file per translation; Purge asks, then empties it | | | |
| Get a Key… opens YouVersion's apps page in the browser | | | |
| The YouVersion API key shows as typed and is still there after a restart | | | |
| "Free Bible API" sits left of Download Translation…, with room above it | | | |
| Library + → Bible Verses… lists the translations downloaded, the last one used chosen; with none, it says to download one | | | |
| Typing John, John 3, John 3:16, 3:16 and 3 lists those verses; words list the verses that have them | | | |
| With a YouVersion key: a YouVersion heading under Downloaded, your language's translations first; the search finds others | | | |
| A wrong key, or no key: no YouVersion heading. Offline: "Can't reach YouVersion" under it | | | |
| A YouVersion translation: John 3 shows "Loading…", then its verses; words say they need a downloaded translation | | | |
| Importing YouVersion verses: Song info shows the translation and its copyright | | | |
| Clicking a verse found by words shows its chapter with the verse chosen | | | |
| In a downloaded ASV or FBV, typing John (or Mark, Acts) lists the whole book, skipping verses it leaves empty such as John 5:4 | | | |
| Click, then Shift-click: the run is chosen and named at the bottom; Import… asks for a theme, then a category | | | |
| The deck's slides hold as many lines as the theme allows, with small raised verse numbers; Song info shows the translation | | | |

## Networking and remotes

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Settings → Connections shows Displays, Networking and Remote Controller; the sidebar's links scroll to each | | | |
| Listen on the network: "Listening at http://…:8543", and under it "Make sure your firewall is off or allows port 8543"; a device's browser at that address gets nothing (refused) until the Web Remote is downloaded | | | |
| The port can't be changed while listening; changed while off, it is used next time | | | |
| Another program on the port (`python3 -m http.server 8543`): turning networking on says the port is in use, and the switch turns off | | | |
| Quit with networking on: the next launch listens again without slowing startup | | | |
| The system's firewall asks once, the first time OpenPresenter listens | | | |
| Host Web Remote is grayed out until Download is clicked; Download shows the version and size, then Check for Updates says "Up to date." | | | |
| With Host Web Remote off, a device at the address is refused; on, it gets the remote, and its corner says Connected | | | |
| Offline, Download says it couldn't contact GitHub | | | |
| With networking and Host Web Remote on, a QR code as tall as the Web Remote options sits beside them; a phone's camera opens the remote from it. It goes when either is turned off | | | |
| The address after "Listening at" can be selected with the mouse and copied | | | |
| Download: the top bar's downloads bar fills, and hovering says it is the Web Remote; with a Bible translation downloading too, hovering lists both | | | |
| Delete… is red | | | |
| With many displays or paired devices, their boxes stay the same size and scroll | | | |
| Delete… asks, then removes the files; Host Web Remote turns off and grays out | | | |
| Check for updates on launch: with an older version installed (edit version.json), a minute after launch it offers the newer one | | | |
| Check for updates on launch is grayed out until the Web Remote is downloaded | | | |
| The displays box is a third taller and as wide as the page | | | |
| "Require password for new devices" grays out with "Allow new devices" off; unchecked, the password field hides | | | |
| With Allow Controller off, the Web Remote says "Nothing to connect to"; turned on, a Controller button appears without reloading | | | |
| Controller on a new device: it shows in OpenPresenter's devices box with a green PAIRING: XXX-XXX matching the device's code; a wrong password says so; the right one pairs, with the name in the device's navbar | | | |
| The device's name is in its navbar; the pencil edits it in place (Enter or tapping away saves, Esc cancels, 20 characters at most), and OpenPresenter's list follows within a moment, while pairing too | | | |
| The trash icon on a pairing device stops it, and the device says OpenPresenter stopped the pairing | | | |
| Paired devices say Connected (blue) or Disconnected (red), with only a trash icon | | | |
| Under Web Remote: "Works in Chrome 96+, Firefox 105+ and Safari 16.4+", read from the downloaded remote | | | |
| A fresh library: everything under Networking and Remote Controller is off except Check for updates on launch | | | |
| A browser too old for the remote (Safari 13) says it is too old instead of waiting | | | |
| Without a required password, a device pairs with none; required but empty, it is refused | | | |
| A paired device reopened starts at home; tapping Controller signs in without pairing, also with Allow new devices off |
| The logo goes home, and OpenPresenter shows the device Disconnected; Controller connects it again |
| Home's Controller card rises into view each time home shows; every screen change fades (350 ms) |
| On a phone's width the navbar shows the logo and OpenPresenter, the name and only the green or red dot | | | |
| Removing a device in OpenPresenter sends it home, and it has to pair again | | | |
| Restarting OpenPresenter with a device open: it reconnects and signs in again on its own | | | |
| Controller: with no playlist, Previous and Next are grayed out; with nothing live, Previous is grayed out and Next shows the first slide; at the last slide Next grays out, at the first Previous does; slides turned off are skipped | | | |
| Controller → Macros: the pinned macros with their symbols; tapping runs one, lit (and not tappable) until it is done; pinning or unpinning one in OpenPresenter changes the list | | | |
| Controller → Props: each prop's picture and name; tapping puts it on every display (lit), again takes it off; one put on in OpenPresenter or by a macro lights up; a prop added or edited in Overlays shows within a second | | | |
| Controller: Previous and Next are arrows of the same size; each press flashes the theme's highlight and fades back (350 ms); tapping quickly never zooms on an iPhone (pinching still does) | | | |
| On the Web Remote's Slides view, tapping a slide makes it live on OpenPresenter; after an unsaved edit to the playlist, tapping does nothing until it is saved | | | |
| The Web Remote matches Settings → UI Theme (Violet, Dark, Orange), also on its home and pairing screens; changing the theme changes open remotes at once; reopened, it starts in the last theme | | | |
| Controller → Timers: start, stop and reset match OpenPresenter's list; a running one counts down on the device within a second of OpenPresenter; one that keeps counting goes red below zero; a time-of-day timer shows its time until started | | | |
| Controller with the OpenPresenter Examples playlist open: "Getting slides" once, then the live slide above Previous and Next, as on the display (fonts, pictures, shapes); a video shows its poster, a camera or display a gray box | | | |
| Change slides in OpenPresenter: the remote follows at once; reload the remote: the slide shows again without fetching (no "Getting slides") | | | |
| Tap Next with OpenPresenter's network off: "Going to the next slide" stays; turn networking back on: it goes to the next slide once, and the line goes; tapping Previous while waiting changes the line to "Going back a slide" | | | |
| Edit a slide in OpenPresenter: the remote keeps the saved slide until Save (or an autosave); then only the changed pictures are fetched | | | |
| A new playlist never saved: the remote says "Please save the playlist on OpenPresenter to view the slides." until it is saved | | | |
| Add a slide without saving and make it live: the remote shows an X and the same message | | | |
| An older remote or OpenPresenter (different data): "Update OpenPresenter or the Web Remote to see slides", and the buttons still work | | | |
| Safari 14 or Chrome 90: "Slides can't show in this browser", and the buttons still work | | | |

## Mirroring

Two computers on one network, the same build on both: the master with Networking and Mirroring on, the mirror connecting to it.

| Test | macOS | Windows | Linux |
|---|---|---|---|
| Settings → Connections shows Mirroring between Networking and Remote Controller; the sidebar's Mirroring link scrolls to it | | | |
| Your name starts as the computer's name; a color is picked; clicking another swatch rings it | | | |
| Connection → Mirror OpenPresenter Instance…: the master's address and 8543; Connect shows a code that matches the master's green PAIRING: code; with a password required, a wrong one says so, the right one pairs | | | |
| The mirror gets the master's playlist, its title the master's file name; the mirror's displays go blank | | | |
| Editing a slide's text, moving an element or adding a slide on either computer shows on the other within a moment, pictures included | | | |
| Both edit different elements of one slide at once: both edits stay | | | |
| The mirror's selection and open slide stay put while the master adds or moves slides | | | |
| Clicking a slide, Next, Previous, Clear and Black on the mirror go live on the master; the mirror shows what is live | | | |
| Undo on either computer takes back only its own edit | | | |
| File → Save on the mirror saves the master's file; New, Open, Open Recent, Save As and the imports are grayed out | | | |
| A mirror shows no Overlays or Macros tab and no Library in the Show sidebar (Playlist and Reflow only); they come back after Stop Mirroring | | | |
| Under the mirror's output preview, Macros, Props and Timers are the master's (props with pictures); running a macro, putting a prop on or off, and starting, stopping or resetting a timer happen on the master and light up on both; there is no + for timers, and Edit and Delete are grayed out | | | |
| Connection → Stop Mirroring brings the mirror's own playlist back as it was, unsaved changes too | | | |
| Turning Mirroring or networking off on the master ends it; the mirror says Mirroring ended and gets its own playlist back | | | |
| Connecting again later signs in without pairing; Remove on the master makes it pair again | | | |
| The master gets a toast in the top right when a mirror connects and when it leaves; its X closes it, or it goes after 15 seconds | | | |
| Both top bars show the others' faces (initials in their colors) beside the display dot; hover for the name | | | |
| The mirror's top bar shows the master's address and port; its saved dot follows the master's, Save on the mirror included; opening another playlist on the master renames the mirror's | | | |
| A slide open in the other computer's Edit tab has a border in their color and their face; with both on it, both faces overlap and the border takes the color of whoever edited last | | | |
| An element selected on one computer is outlined in that person's color on the other, which can't select, drag, type into, hide or delete it; it frees up when they select something else, leave the slide or the Edit tab | | | |
| A video on the master shows its picture in the mirror's editor; a video added on the mirror (a long one too) plays on the master's displays once it has arrived, and the master's memory stays steady meanwhile | | | |
| Typing in a Reflow box on one computer outlines that box in the typer's color on the other, shows their face on the slide, and the box can't be typed in there until they click away | | | |
| On the mirror, a Live Input's Source menu lists the master's cameras, sound inputs and displays (the master's output displays marked), not the mirror's; its preview shows the master's source, a few pictures a second, and the wave moves with the master's sound; it stops when the Live Input is deselected | | | |
| With Allow mirrored users to control live slides off on the master, slide clicks, Next, Previous, Clear, Black and the quick menu on the mirror do nothing live and the mirror shows Live control is off on the master; editing still works; turning it back on allows them again at once | | | |
| While mirroring, the mirror's Networking switch is grayed out and says Off while mirroring, and comes back on after Stop Mirroring; the master's Mirror OpenPresenter Instance… is grayed out while a mirror is connected | | | |
| A different version on either side is refused with "It runs another version of OpenPresenter." | | | |

## Reference hardware

Potato macOS: a ~2015 Intel Mac with macOS 10.15. Potato Windows: a ~2015 Intel laptop with integrated graphics, 8 GB and Windows 10.

| Test | Potato macOS | Potato Windows | Church iMac Pro |
|---|---|---|---|
| Starts in under a second | | | |
| No stutter changing slides, with video | | | |
| A full service on the real projector | | | |
