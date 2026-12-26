# Slide renderer

Draws a slide as an image. Each slide is drawn once, and the image is then shown as often as needed, which keeps OpenPresenter fast. The output engine and the operator both use it, so slides look the same everywhere. It has no window and does not use the graphics card.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: how drawing works, and what other crates can use. |
| [`src/renderer.rs`](src/renderer.rs) | Draws a slide, one element after another. |
| [`src/element_alone.rs`](src/element_alone.rs) | Draws one element on its own, and turns it. |
| [`src/moving_layers.rs`](src/moving_layers.rs) | Splits a slide with videos into the images below, between and above them. |
| [`src/placement.rs`](src/placement.rs) | Fits the slide into the image, with black bars if the shapes differ. |
| [`src/fonts.rs`](src/fonts.rs) | The fonts that come with OpenPresenter, and where they and the library's fonts folder are. |
| [`src/added_fonts.rs`](src/added_fonts.rs) | Loads the library's fonts folder (fonts that came inside files), and new files put in it later. |
| [`src/carried_fonts/index.rs`](src/carried_fonts/index.rs) | One shared list of every font on the computer, to tell which fonts a file needs to carry or install. |
| [`src/carried_fonts/carry.rs`](src/carried_fonts/carry.rs) | The font files to put inside a saved file, and the families left out. |
| [`src/carried_fonts/permission.rs`](src/carried_fonts/permission.rs) | Whether a font's maker allows sharing it (OS/2 `fsType`). |
| [`src/carried_fonts/system.rs`](src/carried_fonts/system.rs) | Whether a font came with the operating system, whose license keeps it there. |
| [`src/images.rs`](src/images.rs) | Decodes the pictures on slides, keeps the last ones, and draws them; takes pictures a browser decoded itself (the web remote). |
| [`src/text/layout.rs`](src/text/layout.rs) | Lays text out in its box: font, lines, alignment and spacing. |
| [`src/text/autosize.rs`](src/text/autosize.rs) | Finds the largest size at which text fits its box. |
| [`src/text/drawing.rs`](src/text/drawing.rs) | Draws the laid-out text, and stretches justified lines. |
| [`src/text/decorations.rs`](src/text/decorations.rs) | Draws underlines and strikethroughs at the size and level of their letters. |
| [`src/text/effects.rs`](src/text/effects.rs) | Draws the shadow and the outline of letters. |
| [`src/text/blur.rs`](src/text/blur.rs) | Blurs a shadow. |
| [`src/text/carets.rs`](src/text/carets.rs) | Where the caret and the selection are in a text box, for typing in the editor. |
| [`src/text/families.rs`](src/text/families.rs) | Lists the fonts on the computer, and picks the nearest weight. |
| [`src/text/label.rs`](src/text/label.rs) | Draws a line of text on its own, for labels. |
| [`src/shapes/paths.rs`](src/shapes/paths.rs) | The paths of rectangles, ellipses, triangles, stars and hearts, and the colors and gradients that fill them. |
| [`src/shapes/line.rs`](src/shapes/line.rs) | Draws lines, curved or straight, with their arrowheads. |
| [`src/shapes/outline.rs`](src/shapes/outline.rs) | Draws solid, dashed and dotted outlines. |
| [`src/placeholders/video.rs`](src/placeholders/video.rs) | What stands in for a video where it can't play. |
| [`src/placeholders/live_input.rs`](src/placeholders/live_input.rs) | What stands in for a camera, display or sound input. |
| [`src/placeholders/audio.rs`](src/placeholders/audio.rs) | The icon that stands for a sound. |
| `mod.rs` in other folders | Only lists the files in its folder. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
| [`fonts/`](fonts/) | The font files that come with OpenPresenter, and their licenses. |
