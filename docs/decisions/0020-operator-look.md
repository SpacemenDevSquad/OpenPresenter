# 0020 — The operator window's look

- **Status:** Accepted

## Decision

**Graphite panels, one accent.** The window is almost black, with separate dark panels 8 points apart and no lines between them. Blue is for the main button and for what is on; gray for the chosen row. Violet marks selected slides and elements and a running macro. Red means live, or a warning. Only a dark theme. The colors, corners, gaps and font are in `Theme` (`ui/theme.slint`).

**No tabs.** The screens are buttons with an icon and a word in a slim top bar, with the playlist's name in the middle and the number of displays showing at the right. Problems with the output replace that number. Choices inside a panel are a boxed row (`Segments`).

**One font everywhere:** Source Sans 3, drawn for interfaces and already shipped for slides (ADR-0002), at 14 points. Headings are semibold, not bold.

**Slides keep their own look.** `SlideCard` is what operators read at a glance during a service, so the redesign left it alone.

The design was picked from mockups made with Figma's AI.

## Why not

- **Each system's own font:** widths and weights differ, so nothing could be lined up for all three.
- **Inter or Geist:** good, but another font to ship.
- **A vertical bar of icons:** takes width from the slides.
