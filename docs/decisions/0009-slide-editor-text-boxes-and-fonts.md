# 0009 — Slide editor: text boxes, slide sizes and fonts

- **Status:** Accepted; slides as elements, Autosize and colours are changed by ADR-0010
- **Date:** 2026-11-22
- **Phase:** 4

## Context

Phase 4 Part 2 adds the slide editor. The project owner decided:

- **Layout of the Edit tab:**
  - a left sidebar that scrolls through every slide of the open presentation, or of the library song being viewed;
  - the slide itself in the centre, edited in place;
  - a right toolbar for changing the selected element.
- **Text boxes:** insert, move (drag), resize (handles), delete, and type text **directly on the slide**.
- **Styling is per text box** (not per character):
  - colour, font, weight, italic, underline, strikethrough;
  - left / centre / right alignment;
  - a font size with a **Shrink to fit** option.
- **Fonts:** a set of bundled OFL fonts plus the user's own system fonts. A slide whose font isn't installed falls back to Noto Sans, and the editor says the font is missing.
- **Slide size per presentation** (16:9, 4:3, …). A screen of a different shape shows the whole slide with black bars.
- **No old files.** Until 1.0 nobody depends on this app, so older `.opp` files and database contents are not converted.
- The bundled fonts are **embedded a second time** in the operator for Slint, instead of using Slint's unstable runtime font API.

Until now a slide was a single string, drawn white, centred and auto-fitted in Noto Sans Regular (ADR-0002).

## Decision

### Model

- `Slide { text_boxes: Vec<TextBox> }`. Every `TextBox` holds:
  - its position and size on the slide (whole slide pixels);
  - its text;
  - a `TextStyle`.
- `TextStyle` holds the font family name, font size (slide pixels), shrink to fit, weight (100–900), italic, underline, strikethrough, colour (RGB) and alignment.
- Text is always centred vertically in its box.
- `SlideSize { width, height }` lives on `Presentation` and on `LibrarySong`. The editor offers 16:9 (1920×1080), 16:10 (1920×1200) and 4:3 (1440×1080).
- Changing a slide size, or adding a library song to a presentation of another size, scales the boxes to match.
- Whole numbers keep `Slide` comparable and hashable, and keep files small.
- Plain text (the text import) becomes one text box per slide in the default style: Noto Sans 400, white, centred, shrink to fit, filling the slide inside a 5% margin. This matches what Phase 1 drew.

### Versions

- The protocol goes to **version 2**.
- `.opp` and `.oplib` share one container version, which goes to **format 2**. Format 1 files get a new "saved by an older test version" error. The test fixtures are replaced by version 2 ones.
- The database goes to **schema 2**. A schema-1 database (only ever on the owner's test machine) has its songs table emptied; displays, settings and categories stay.

### Rendering (`slide-render`)

- `render(slide, slide_size, width, height)` draws at any pixel size. It scales the slide to fit, adds black bars on the sides that don't match, and clips each text box to the slide area.
- Shrink to fit uses the Phase 1 method inside each box: the largest whole size, no larger than the chosen size, at which the typed lines fit. Only if that isn't possible does it allow wrapping, and it never goes below 25% of the chosen size.
- Underline and strikethrough use cosmic-text's own decoration drawing.
- `fitted_font_sizes` reports the size each box was drawn at, so the editor can type at the same size.

### Fonts

Bundled (all SIL Open Font License 1.1, about 9.6 MB in total), in `crates/slide-render/fonts/<family>/` with each family's `OFL.txt`:

| Family | Files | Notes |
|---|---|---|
| Noto Sans | upright, italic | Default. **Trimmed** to Latin, Greek and Cyrillic, width axis fixed at 100 (allowed: no Reserved Font Name). |
| Noto Serif | upright, italic | Trimmed the same way. |
| Montserrat, Open Sans, Playfair Display, Source Sans 3, Bitter, Raleway, Lora | upright, italic | Unchanged files from google/fonts. |
| Oswald | upright | Has no italic. |
| Bebas Neue | regular | Single weight. |

- Variable fonts give every weight from one file. cosmic-text 0.19 applies the weight axis both when shaping and when drawing.
- **Bitter** replaces Roboto Slab, which is Apache-2.0, not OFL. **Lora** replaces Merriweather (9 MB). Lato was dropped, because it ships as 18 static files (12 MB).
- Noto Sans and Noto Serif were trimmed once with the `fonttools` Python tool (`varLib.instancer`, then `pyftsubset`). This is a one-off step, not a build dependency; the exact command is in `crates/slide-render/fonts/README.md`.
- The five families with a Reserved Font Name (Playfair Display, Source Sans 3, Raleway, Lora, and Bitter, which reserves "Bitter Pro") are shipped unmodified, so they keep their names.

**System fonts** are loaded only when needed. A `SlideRenderer` starts with the bundled fonts only (fast, and identical everywhere for snapshot tests). The first time a slide names a family that isn't bundled, it scans the system fonts once, on its own drawing thread (`fontdb::Database::load_system_fonts`, already part of cosmic-text's `std` feature). The operator lists the system families on a background thread the first time the Edit tab opens. Startup never scans fonts.

**The operator embeds the fonts a second time** with `import "….ttf";` in its `.slint` files, so the text box being typed in uses the same font. The release binaries grow by the bundle size twice in the operator and once in the output engine.

### Editor behaviour

- The editor edits the presentation, or the library song being viewed. Edits to a library song are saved to the database right away.
- Edits to the presentation mark it unsaved and are sent to the output engine with `UpdatePresentation`, so a live slide updates. This happens when an edit *finishes* (mouse released, typing ended, a toolbar change), not on every mouse move or key press.
- Each edit redraws the centre with `slide-render` on the preview thread; only the newest request is drawn. While a box's text is being typed, that box is left out of the drawing, and a Slint text field with the same font, size, weight, colour and alignment sits on top. Underline and strikethrough show once typing ends, because Slint's text field can't draw them.

## Alternatives considered

| Option | Why not |
|---|---|
| Style selected characters (rich text) | Slint's text field can't show mixed styles while typing, so this needs a custom text editor. The owner chose whole-box styling. |
| Fixed 16:9 slides only | The owner wants a slide size per presentation, for 4:3 projectors. |
| Slint's `unstable-fontique-012` runtime font API (one copy of the fonts) | It can change in a minor Slint release; the owner preferred the stable build-time import. |
| Load all system fonts at startup | A scan can take hundreds of milliseconds, which breaks the launch budget. |
| Ship fonts unmodified, including Merriweather and Lato | About 30 MB, then doubled in the operator. |
| Float coordinates | `f32` can't be `Eq`/`Hash`, and whole slide pixels are precise enough. |

## Consequences

- ADR-0002's "bundled Noto Sans Regular only" is replaced by the font rules above. Slides that use only bundled fonts still look the same on every machine. Slides that use system fonts depend on what the machine has installed.
- The output engine scans system fonts the first time a presentation uses one. This happens on its drawing thread, so the projector never stalls, but that first slide appears a little later.
- Installers (Phase 10) must include every family's `OFL.txt`.
- Moving a `.opp` to a computer without a slide's system font shows Noto Sans in its place. Embedding fonts in `.opp` files could come later (features.md → Future).
- A Slint upgrade can't break font loading. The price is a larger operator binary.
