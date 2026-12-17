# 0002 — Slides are drawn once; fonts come from one folder

- **Status:** Accepted

## Decision

**Draw once, show many times.** `slide-render` draws a slide on the CPU (cosmic-text for text, tiny-skia for shapes) into an image, which is cached and uploaded once as a texture. Showing a slide is one quad; a crossfade is two. Nothing is redrawn while nothing changes.

**Threads in the output engine.** The window thread handles events and the GPU. A `slide-render` thread draws the live, next and previous slides ahead of time. A `keep-awake` thread keeps the displays on.

- Images are made at each window's exact pixel size and shared by windows of the same size. A resize starts a new *generation*, and older requests and results are dropped.
- Crossfades blend in sRGB, like a video mixer. A fade interrupted by another captures the current mix and continues from it, so nothing jumps.
- Every window starts a fade at the same moment, once its image is ready everywhere.
- Vsync paces fades. A low-power GPU is preferred.

**Autosize** finds the largest whole font size at which the text fits its box. Lyrics have deliberate line breaks, so typed lines stay unwrapped unless wrapping would make the text more than twice as large.

**Fonts.**

- Eleven OFL families ship in **one folder** that both programs read (`crates/slide-render/fonts`, with licenses). It is looked for as `fonts` beside the program, then `../Resources/fonts` (macOS), `../share/openpresenter/fonts` (Linux), then the crate's folder (development). Files are memory-mapped, so the system keeps one copy.
- The operator hands the same files to Slint through its `unstable-fontique-012` feature when the Edit tab first opens. One of them, Source Sans 3 upright, is the windows' own font, so it is read at startup (about 650 KB).
- **The computer's own fonts** are scanned only when a slide first names one, on the drawing thread. Startup never scans fonts.
- A missing font shows in Noto Sans, and the editor says so.

## Why not

- **Vello:** GPU-heavy; wrong for weak integrated graphics.
- **Scanning system fonts at startup:** hundreds of milliseconds.
- **Fonts compiled into both programs:** 10 to 20 MB for nothing.
- **winit 0.31:** still in beta when chosen. On 0.30 a few `objc2` crates compile twice; upgrade both together.

## Watch out

- Snapshot tests depend on exact glyphs. Changing a font, cosmic-text or Autosize means reviewing the PNGs.
- cosmic-text ignores a color's opacity for letters but not for underlines, so text is laid out opaque and `slide-render` applies the opacity.
- Each prepared slide holds about 8 MB of GPU memory at 1080p and 42 MB at 4K.
- All output windows draw from one thread, so fades run at the slowest display's rate. Drawing each on its own thread is listed in `features.md`.
- `unstable-fontique-012` may change in a minor Slint release.
