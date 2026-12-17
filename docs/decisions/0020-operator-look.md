# 0020 — The operator window's look

- **Status:** Accepted

## Decision

**Graphite panels, one accent.** The window is almost black, with separate dark panels 8 points apart and no lines between them. Blue is for the main button and for what is on; gray for the chosen row or choice. The open screen's icon fills with the logo's blue and violet. Colors take 0.35 s to change under the pointer; slide cards change at once. Violet marks selected slides and elements and a running macro. Red means live, or a warning. Only a dark theme. The colors, corners, gaps and font are in `Theme` (`ui/theme.slint`).

**No tabs.** The screens are buttons with an icon and a word in a slim top bar, with the playlist's name in the middle and the number of displays showing at the right. Problems with the output replace that number. Choices inside a panel are a boxed row (`Segments`).

**One font everywhere:** Inter, at 13 points, shipped with the slide fonts (ADR-0002; it adds 0.9 MB). Headings are semibold, not bold.

**The top bar is the title bar on macOS.** The system's title bar is see-through over ours, so the close, minimize and zoom buttons sit in our bar (`src/title_bar.rs`). Empty parts of the bar move the window. Windows and Linux keep their own title bar.

**Sidebars resize** by dragging the gap beside them on Show, Edit and Overlays, up to 36% of the window. Widths are kept as settings. Reflow is as wide as Playlist and Library, and its text grows with the sidebar.

**Slides keep their own look.** `SlideCard` is what operators read at a glance during a service, so the redesign left it alone.

The design was picked from mockups made with Figma's AI.

## Why not

- **Each system's own font:** widths and weights differ, so nothing could be lined up for all three.
- **Source Sans 3:** already shipped, so nothing to add, but Inter looked clearly better.
- **A vertical bar of icons:** takes width from the slides.

## Watch out

- macOS moves the three buttons back after every resize or title change, so they are placed again before each drawing. That relies on how AppKit nests its title bar views; if that changes, they simply stay where macOS puts them.
