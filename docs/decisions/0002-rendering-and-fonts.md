# 0002 — Slides are drawn once; fonts come from one folder

- **Status:** Accepted

## Decision

**Draw once, show many times.** `slide-render` draws a slide on the CPU (cosmic-text for text, tiny-skia for shapes) into an image, which is cached and uploaded once as a texture. Showing a slide is one quad; a transition is the same quad sampling two images, worked out per pixel in the shader, so every kind costs about the same. Confetti looks for the pieces over each pixel among the few that can reach it. Nothing is redrawn while nothing changes.

**Threads in the output engine.** The window thread handles events and the GPU. A `slide-render` thread draws the live, next and previous slides ahead of time. A `keep-awake` thread keeps the displays on. Each output window has a `frames` thread that only waits for its display's next frame buffer (the wait for vsync), then tells the window thread, which draws into it at once. So each display fades at its own refresh rate, and the window thread never waits on a display. These threads sleep while nothing moves; the hand-off costs about 5 µs a frame.

- Images are made at each window's exact pixel size and shared by windows of the same size. A resize starts a new *generation*, and older requests and results are dropped.
- Fades blend in sRGB, like a video mixer. A new slide during a transition ends the running one at once and starts from there, so quick clicks never stack transitions. None is a cut, and so is an edit of the slide on screen.
- Every window starts a fade at the same moment, once its image is ready everywhere.
- Vsync paces fades. A low-power GPU is preferred.

**Autosize** finds the largest whole font size at which the text fits its box. Lyrics have deliberate line breaks, so typed lines stay unwrapped unless wrapping would make the text more than twice as large.

**Fonts.**

- Twelve OFL families ship in **one folder** that both programs read (`crates/slide-render/fonts`, with licenses). It is looked for as `fonts` beside the program, then `../Resources/fonts` (macOS), `../share/openpresenter/fonts` (Linux), then the crate's folder (development). Files are memory-mapped, so the system keeps one copy.
- The operator hands the same files to Slint through its `unstable-fontique-012` feature when the Edit tab first opens. One of them, Inter, is the windows' own font, so it is read at startup (0.9 MB, under a millisecond).
- **The computer's own fonts** are scanned only when a slide first names one, on the drawing thread. Startup never scans fonts.
- A missing font shows in Noto Sans, and the editor says so.

**Fonts inside files.** So that a playlist looks the same on another computer, saving it carries the fonts its slides use that don't ship with OpenPresenter: every face of each family, in a fonts section of the file (0004). `.opp`, `.opd`, `.oplib` and `.opb` all carry them.

- A font whose maker forbids sharing it (the OS/2 `fsType` says *restricted*, or bitmap-only) is left out, and so are fonts that came with macOS (`/System/Library/`): their licenses allow use only on that Mac. Saving still succeeds; a note names the fonts left out, once per run. Other computers show Noto Sans for them.
- Opening a file puts each carried font this computer lacks in the library's **fonts folder** (`media/fonts`, beside `media/images`). Fonts it has already (bundled, installed or in the folder) are skipped. Both programs read the folder like the computer's own fonts: when a slide names a family they haven't found, they load the folder's new files first. The editor hands the folder's files to Slint with the bundled ones.
- Fonts are never cleaned up on their own. **Settings → Media** opens the folder or purges it: a purge keeps the fonts that a library deck, prop, theme or screen uses, or the open playlist (with its undo history and clipboard), and runs on a background thread.
- Which fonts are where comes from one shared list of every font (bundled, system and folder), made the first time a file is saved or opened with a font that isn't bundled, or when the Edit tab opens. Making it takes 12 to 37 ms on an M1 Pro; after that, a question takes under 0.2 ms.
- Backups don't name fonts one by one, so restoring an older backup keeps the folder as it is. Moving the library copies the whole media folder, fonts included.

## Why not

- **Vello:** GPU-heavy; wrong for weak integrated graphics.
- **Scanning system fonts at startup:** hundreds of milliseconds.
- **Fonts compiled into both programs:** 10 to 20 MB for nothing.
- **winit 0.31:** still in beta when chosen. On 0.30 a few `objc2` crates compile twice; upgrade both together.

## Watch out

- Snapshot tests depend on exact glyphs. Changing a font, cosmic-text or Autosize means reviewing the PNGs.
- cosmic-text ignores a color's opacity for letters but not for underlines, so text is laid out opaque and `slide-render` applies the opacity.
- Each prepared slide holds about 8 MB of GPU memory at 1080p and 42 MB at 4K.
- A surface can't be reconfigured while it has a frame buffer out. Resizing goes through `FrameGate::pause`, which waits for a fetch underway and drops a buffer not yet drawn.
- On Metal and Direct3D 12 the vsync wait is in fetching the buffer, so it happens on the `frames` thread. Some Vulkan drivers wait when presenting instead, on the window thread.
- `unstable-fontique-012` may change in a minor Slint release.
- Slint can't forget a font, so a purged font stays in the editor's font list until OpenPresenter restarts.
