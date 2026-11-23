# 0002 — Phase 1 text rendering and output engine

- **Status:** Accepted; the font rules are changed by ADR-0009
- **Date:** 2026-11-22
- **Phase:** 1

## Context

Phase 1 puts lyrics on a projector: slides from a text file, drawn once on the CPU, crossfaded on the GPU, controlled from the keyboard. ADR-0001 chose the libraries in general terms. This ADR records the concrete choices made while building Phase 1: exact crate versions, the font, how text is fitted, how the output engine is threaded, and how the display is kept awake.

Constraints: launch in under 1 s, near-zero idle cost, 60 fps crossfades on ~2015 integrated graphics, identical slide images on every OS (for snapshot tests), GPL-compatible licenses.

## Decision

### Dependencies (approved by the project owner)

| Crate | Version | Used by | Why |
|---|---|---|---|
| `cosmic-text` | 0.19 | slide-render | Text shaping and layout. Default features off: no `fontconfig`, so no system font scan and no system library on Linux. |
| `tiny-skia` | 0.12 | slide-render | The slide canvas. Default features off (no PNG support needed at runtime). |
| `winit` | 0.30 | output | Windows and keyboard. 0.31 is still in beta. Wayland client-side decorations are off, since output windows are fullscreen. |
| `wgpu` | 30 | output | GPU drawing. Metal, DX12, Vulkan and GL backends; the WebGPU (browser) backend is off. |
| `pollster` | 1 | output | Waits for wgpu's async setup calls. |
| `bytemuck` | 1 | output | Turns uniform values into bytes safely. |
| `keepawake` | 0.6 | output | Keeps the display awake on all three OSes. |
| `thiserror` | 2 | slide-render | Error types in library crates. |
| `anyhow` | 1 | output | Error handling in the binary. |
| `tracing`, `tracing-subscriber` | 0.1, 0.3 | output | Logging. `env-filter` is off; the binary filters by crate itself. |
| `insta`, `png` | 1, 0.18 | slide-render (tests only) | PNG snapshot tests. |

Command-line flags are parsed by hand (four flags), not with `clap`, to save compile time.

### Minimum Rust version: 1.89

`wgpu` 30 needs Rust 1.87 and `cosmic-text` 0.19 needs 1.89, so the workspace `rust-version` goes from 1.85 (ADR-0001) to **1.89**. Everyone builds with the latest stable anyway (`rust-toolchain.toml`), so this changes nothing in practice.

### Font: bundled Noto Sans Regular only

- `crates/slide-render/fonts/NotoSans-Regular.ttf` is compiled into the binary (`include_bytes!`), with its license, `OFL.txt`, next to it.
- No system fonts are loaded. This makes startup fast (a system font scan can take hundreds of milliseconds) and makes slide images identical on every machine, which snapshot tests need.
- The locale is fixed to `en-US` for the same reason.
- Noto Sans is under the SIL Open Font License 1.1. Fonts used by a program are treated as separate works, in line with common practice for GPL software that ships OFL fonts. The OFL requires that the license travels with the font, so **installers (Phase 10) must include `OFL.txt`**.

### Auto-fit

Text is fitted inside a margin of 5% on each side:

1. Try the largest whole-pixel font size, from 10% of the image height down to 2.5%, at which **every typed line fits without wrapping**. Lyrics have deliberate line breaks, and wrapping one word onto its own line looks bad.
2. If no such size exists, allow wrapping at word boundaries and search again.
3. If even that fails, use the minimum size, allow words to break, and let the text overflow evenly above and below.

Binary search keeps this to a handful of layouts per slide.

### Output engine design

- **Two threads plus one.** The window thread handles events and the GPU. A `slide-render` thread draws slides into images ahead of time (current, next and previous). A `keep-awake` thread holds the keep-awake request; on Linux this talks to D-Bus, and startup should not wait for that.
- **Generations.** Slide images are drawn at the window's exact pixel size. A resize bumps a generation counter. Requests and results from older generations are skipped, so the burst of resizes while macOS enters fullscreen doesn't queue wasted work.
- **Crossfade in sRGB.** A non-sRGB surface format is preferred, so slide pixels reach the screen unchanged and fades blend like a video mixer. If only an sRGB surface exists, slide textures use an sRGB format so the result looks the same.
- **Interrupted fades.** If a new slide is chosen mid-fade, the current mix is captured into a texture and the new fade starts from that capture. There is no visible jump.
- **Render on demand.** Frames are drawn only while a fade runs (or after a resize). Vsync (`Fifo`) paces the fades.
- **Low-power GPU preferred**, so dual-GPU laptops don't wake the discrete GPU for this small amount of work.
- **Clear vs. black.** Both exist as states, but with no backgrounds yet (Phase 8) both show black.

## Alternatives considered

| Option | Why not |
|---|---|
| `winit` 0.31 beta | Not released yet. Upgrading later is a contained change in `apps/output`. |
| `clap` for flags | Adds compile time for four flags. |
| Loading system fonts | Slow startup, and images would differ between machines. |
| Font shipped as a separate file | Needs path lookup and packaging work now, for no gain over embedding. |
| Writing our own keep-awake code | Needs `unsafe` platform calls on macOS and Windows, and D-Bus code on Linux anyway. |
| Drawing slides on the window thread | 10–20 ms per 4K slide would cause visible stutter. |
| Snapping to the new slide when a fade is interrupted | Visible jump. Capturing the mix costs one extra texture draw per interrupted fade. |

## Consequences

- winit 0.30 and wgpu 30 use different `objc2` versions, so a few crates are compiled twice on macOS (`cargo deny` warns about duplicates). This costs compile time, not runtime. Revisit when winit 0.31 ships.
- Three slide textures sit in GPU memory: about 8 MB each at 1080p and 42 MB each at 4K.
- Snapshot tests depend on exact glyph rasterization. Changing the font, `cosmic-text` or the auto-fit rules means reviewing and updating the PNG snapshots.
- Packaging (Phase 10) must ship `OFL.txt` for the font.
