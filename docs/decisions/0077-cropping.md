# 0077 — Cropping pictures, videos and live pictures

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 10)

## Context

The owner asked to crop **pictures, videos and live inputs** (cameras and display captures). The owner chose:
- **Both ways:** a crop mode on the slide, where the edges are dragged, and a CROP section with Top, Bottom, Left and Right fields.
- **The box shrinks,** as in Keynote and PowerPoint: cutting off the left 20% makes the box 20% narrower, and the picture stays where it was. Nothing stretches.
- **Percent:** a crop stays right when a camera or display changes resolution, or a video is converted smaller.

## Decision

- **Model:** `Crop { left, top, right, bottom }` in hundredths of a percent of the whole picture, on `ImageBox`, `VideoBox` and `LiveInputBox` (`#[serde(default)]`: none). At least 1% of each direction is always left. The element's frame is the part left. `Crop::whole` gives the whole picture's place; `Crop::reframe` gives the new frame when the crop changes, so the picture stays put, also when the element is turned. `Element::crop` and `set_crop` apply to pictures, videos and live pictures only.
- **Drawing:** `slide-render` draws the whole picture (or video poster) larger around the frame and cuts it to the frame's rounded box. The output engine's layer shader takes the amount cut from each side (`OverlayParams.crop`; zero, as buffers start, shows the whole texture), and a cropped video or live picture is decoded at the size its whole picture would show, so the part left stays sharp.
- **Editor:** the CROP section shows for pictures, videos and live pictures, with the four sides in percent (1% steps on the arrows) and a **Crop** button (**Done** in crop mode). Crop mode also starts with a double-click. In crop mode the element gets dark crop handles in place of its resize handles, and the whole picture shows at 35% around it (drawn once by the preview thread), so you see what is cut. Each handle cuts from the edges it sits on, along the element's own sides. Esc, Done, or selecting something else ends crop mode.
- **Versions:** `.opp`/`.opd`/`.oplib` **format 24**, **protocol 31**.

## Alternatives considered

- **The box keeps its size and the part left stretches:** the owner chose a shrinking box, like other apps.
- **Crop in source pixels:** changes meaning when the source's resolution does.
- **Dragging the element in crop mode moves it, picture and all:** changed after the owner tried it. In crop mode, dragging the box moves the crop over the picture instead (it stops at the picture's edges), and the picture stays put.

## Consequences

- Resizing a cropped element keeps its crop (in percent), scaling the part left.
- A sound input, text and shapes have no crop.
