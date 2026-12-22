# 0020 — The operator window's look

- **Status:** Accepted

## Decision

**"Aurora": glass panels without live blur.** The window is a still, dark haze from blue to violet. Over it float see-through panels, the top bar among them, 8 points apart, with round corners and an edge that is brightest at the top, like glass. Dialogs and menus are solid. Blue is for what is on; gray for the chosen row or choice. The open screen's icon fills with the logo's blue and violet. Colors take 0.35 s to change under the pointer; slide cards change at once. Violet marks selected slides and elements, a running macro and a prop that is on. Red means live, or a warning. The colors, corners, gaps and font are in `Theme` (`ui/theme.slint`).

**Three themes** (Settings → User Interface): **Violet**, as above and the default; **Dark**, all grays with no haze; and **Orange**, a black to orange haze with orange highlights. `Theme.choice` picks each color, so a change shows at once. Red for live, green for working, and the colors of macro blocks are the same in all three. There is no light theme.

**Light enough for old computers.** The glass is only see-through color: nothing behind it is blurred. Panels (`Panel`) don't clip their contents to the round corners, because Slint would then draw each panel twice. Drawing a whole window on the processor alone takes as long as with the plain panels before it (Show at 1440 × 900: 2.5 ms against 2.4 ms, on the owner's Mac).

**No tabs.** The screens are buttons with an icon and a word in a slim top bar, with the playlist's name in the middle and the number of displays showing at the right. Problems with the output replace that number. Choices inside a panel are a boxed row (`Segments`).

**One font everywhere:** Inter, at 13 points, shipped with the slide fonts (ADR-0002; it adds 0.9 MB). Headings are semibold, not bold.

**The top bar is the title bar on macOS.** The system's title bar is see-through over ours, so the close, minimize and zoom buttons sit in our bar (`src/window/title_bar.rs`). Empty parts of the bar move the window. In full screen, where macOS hides the buttons, the tabs move into their place. Esc leaves full screen when nothing else has a use for it (a selection, typing, a dialog). Windows and Linux keep their own title bar.

**Sidebars resize** by dragging the gap beside them on Show, Edit, Overlays and Macros, up to 36% of the window. On Macros, arrows at the canvas corners hide either sidebar entirely. Widths are kept as settings. Reflow is as wide as Playlist and Library; a slider sets the size of its text.

**Slides in the Show grid fill their row.** A slider in the grid's lower right corner says how many go in one, from 2 to 5; right is fewer and larger. Their pictures are 320 pixels wide whatever the size, because larger ones would take much more memory.

**Drop-downs, text fields, checkboxes and sliders are our own** (`controls.slint`), because the colors and corners of Slint's can't be changed. Main buttons, sliders and ticked boxes have the logo's blue to violet.

**Colors** are picked in a small pop-out beside their field or divider (`color_picker.slint`), with a bar for opacity where a color can be see-through. A divider changes at once; undo, saving and the output wait until a click outside closes it, so one visit is one undo step. Dividers are never see-through.

**The playlist has a heading:** the opened file's name, large, with its number of items and slides below.

**Slides keep their own look.** `SlideCard` is what operators read at a glance during a service, so the redesign left it alone.

The design was picked from mockups made with Figma's AI.

## Why not

- **Real liquid glass** (blurring what is behind): Slint can't blur what lies behind a panel, and it would cost old graphics chips too much.
- **Each system's own font:** widths and weights differ, so nothing could be lined up for all three.
- **Source Sans 3:** already shipped, so nothing to add, but Inter looked clearly better.
- **A vertical bar of icons:** takes width from the slides.

## Watch out

- **macOS moves the title bar's buttons back** whenever the title, size or "unsaved changes" dot changes. Put them right after its layout, never during it: it then lays the bar out again, and the green button ends up elsewhere.
- **winit's last resize on leaving full screen comes too early:** winit still says full screen. Listen to macOS's own notification instead.
- macOS may log "Window move completed without beginning" after the top bar is clicked or dragged. Starting the move only once the mouse has moved did not stop it, and the cause isn't known. The window still moves as it should.
- **A window's own background must be a plain color** (`Theme.window`), with the haze drawn over it by `Backdrop`. With a gradient there, Slint's renderer (femtovg) doesn't clear the mask it draws lines with, and icons and outlines flash while the window is resized.
- macOS moves the three buttons back after every resize or title change, so they are placed again before each drawing. That relies on how AppKit nests its title bar views; if that changes, they simply stay where macOS puts them.
