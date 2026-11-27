# 0064 — The Macros tab and its block canvas

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 1)

## Context

The owner wants users to build their own small "app shortcuts" (like Apple Shortcuts), so that actions can be done quickly during a service. Users will build them by snapping blocks together, as on Scratch (scratch.mit.edu). The first step sets up the place where macros are built, before any block does anything.

The owner chose:
- a new **Macros** tab between Overlays and Settings, laid out like Edit and Overlays: two sidebars and a center;
- the sidebars **slightly see-through**, floating over a large **dotted grid** that fills the tab;
- the grid can be **zoomed and panned**;
- the **macro list on the left** and the **block palette on the right**;
- **sample blocks** that can be dragged from the palette, moved, and snapped together, with nothing running or saved yet;
- shortcuts **⌘4 Macros** and **⌘5 Settings**.

## Decision

- **Tab:** Macros is tab number 4 inside the program. Settings keeps number 3, so nothing that refers to it changes. The tab bar and the View menu list Macros before Settings.
- **Grid (`ui/macros.slint`):**
  - **Drawing:** the dots, the blocks and their clicks are in one layer, zoomed with Slint's `transform-scale` and moved to pan, so everything scales together and clicks land where they should. The dots are one tiled 24 px image that covers only what is in view, not thousands of separate dots.
  - **Panning:** drag empty space, or scroll.
  - **Zooming:** pinch on a trackpad (Slint's `ScaleRotateGestureHandler`) or ⌘-scroll zooms around the pointer. The **+**, **−** and **=** buttons in the bottom right zoom around the middle, and = goes back to 100%. Zoom stays between 25% and 300%.
  - **Kept between visits:** the zoom and position live in the `Macros` global, so they stay the same when the tab is reopened.
- **Blocks:** blocks are drawn as Scratch draws them: a notch on top, a tab underneath that fits the next block's notch, and a dome on **hat** blocks (which start a macro and always stay on top). Each category has its own color, as in Scratch: Events yellow, Slides blue, Output purple, Control orange. The sample blocks are "when this macro runs", "next slide", "previous slide", "clear", "black screen" and "wait 1 second".
- **Canvas logic (`controller/macros.rs`, tested):** the controller keeps the blocks in stacks, in canvas units.
  - **Dragging a block** takes it and every block under it, as in Scratch.
  - **Snapping:** a dragged stack snaps when its top-left corner comes within 32 units of either the bottom of any block (it is inserted there, and the blocks below move down) or the top of a stack (it goes on top). A hat block can't go under another block, and nothing goes on top of a hat block.
  - **Preview:** a gray shadow shows where the blocks will snap.
  - **Deleting:** dropping blocks on the palette deletes them.
  - **Rows:** the window draws one row per block, kept in place while dragging, so the block being dragged keeps the mouse. The blocks being dragged are drawn again on top of everything else.
- **Sidebars:** both are the surface color at 82% opacity, with a line on their inner edge. The palette has a column of category buttons (a colored dot and a name) that jump to their blocks. The macro list shows one "Untitled Macro" for now.

## Alternatives considered

- **A dot per grid point** (thousands of small shapes): far more work for the window on every pan and zoom than one tiled image.
- **Drawing the grid in the controller** as an image redrawn on every pan: this would put work on every mouse move that the GPU does for free with a tiled image.
- **Keeping the canvas in the window only** (Slint state): the stacking and snapping rules will grow into how macros are saved and run, so they belong in tested Rust code.

## Consequences

- Nothing about macros is saved yet: no file format, protocol or database change.
- The macro list, block inputs (such as a slide number or a key), and running macros come in later steps, designed with the owner.
