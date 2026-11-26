# 0053 — Any number of videos (and other moving elements) on a slide

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 5: animated GIFs, which need this first)
- **Changes:** ADR-0037 (one video per slide, between two images)

## Context

The output played one video per slide: the slide was drawn as an image under the video and one over it, and one player filled a texture in between. With animated GIFs coming, the owner asked for **no limit**: any number of videos and GIFs moving on one slide. Whether that suits a given computer is the user's choice; OpenPresenter's job is to make each one as cheap as it can.

## Decision

- **`slide_render::SlideRenderer::render_moving`** splits a slide around every element the caller says moves:
  - still images and moving elements, bottom to top, in the slide's order;
  - each moving element's background goes into the image under it, and its outline into the one over it;
  - **still images that would show nothing are left out**, so 25 videos side by side cost two still images (the background and anything over them), not 26.
- **The output engine** keeps one player per moving piece, in the slide's order. A video already playing carries on when the next slide has it too (motion backgrounds), as before.
  - Each window has one **composer**: a render pass drawing every layer (one quad each) into the slide's image whenever a picture changes. Its bind groups are made once per slide.
- **Cheaper per video:**
  - **Pictures are made at the size they are shown** (never larger than the video), so a quarter-screen video costs about a quarter of the conversion to RGBA and of the copy to the GPU.
  - **Frames are batched:** players' new pictures wake the window thread once (a flag), then every texture is updated and each window composed once, however many videos moved.
- **Fixed on the way:** a window opening while a video slide was already live (the first window, or a display connected mid-video) showed the slide without starting its videos. The output now remembers which slide its players are for and starts them when a window can show it.

## Measured

macOS, Apple Silicon (M1 Pro), release build. Output on the built-in display at 4112 × 2658 (120 Hz), with the `--debug` overlay. A 1920 × 786 H.264 trailer, muted, in a grid:

| Videos | Output CPU (share of one core; 10 cores) | Memory | Drawing a frame | Frames shown per second |
|---:|---:|---:|---:|---:|
| 1 | about 21% | 430 MB | 0.2 ms | 76+ |
| 4 | about 56% | 470 MB | 0.2 ms | 100+ |
| 9 | about 88% | 530 MB | 0.2 ms | 100+ |
| 16 | about 96% | 630 MB | 0.2 ms | 100+ |
| 25 | about 130% | 790 MB | 0.23 ms | 110 |

All 25 played smoothly. The remaining cost is decoding and the conversion to RGBA on the processor; converting on the GPU instead is the next step if older computers need it.

## Alternatives considered

- **One moving element per slide** (others still) — simplest; the owner wants no limit.
- **A full-size image between every pair of moving elements** — memory grows with each video; empty ones are left out instead.

## Consequences

- Memory and processor use grow with the number of videos; the user decides how many their computer handles.
