# Model

The plain data that everything else is built on: slides and what is on them, presentations, themes, props, screens, macros and the library. It only describes things. It reads no files, draws nothing, and depends on no other OpenPresenter crate.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: its rules, and what other crates can use. |
| [`build.rs`](build.rs) | Works out the data fingerprint: a hash of the code, so a program can tell whether it reads the same data. |
| [`src/display_split.rs`](src/display_split.rs) | Splitting one display into a grid of outputs, for a video splitter. |
| [`src/defaults.rs`](src/defaults.rs) | What a new slide starts with: the font, the fade time and the margins. |
| [`src/frame.rs`](src/frame.rs) | The size of a slide, and the place, size and rotation of things on it. |
| [`src/color.rs`](src/color.rs) | Colors, and writing them as hex codes. |
| [`src/gradient.rs`](src/gradient.rs) | What turns a color into a gradient: its second color and its angle. |
| [`src/presentation.rs`](src/presentation.rs) | A playlist and what can be in it, and its slides counted in order. |
| [`src/library.rs`](src/library.rs) | A presentation as the library keeps it, with its title, category and song details. |
| [`src/designs.rs`](src/designs.rs) | Themes, props and screens, and putting one on a slide. |
| [`src/stored_media.rs`](src/stored_media.rs) | A stored picture, video or sound, named by a fingerprint of its contents. |
| [`src/tag.rs`](src/tag.rs) | The names items, slides and elements have while open, never saved, and giving copies names of their own (ADR-0024). |
| [`src/slides/slide.rs`](src/slides/slide.rs) | A slide: made from text, split, joined and resized, and the transition into it. |
| [`src/slides/actions.rs`](src/slides/actions.rs) | What a slide does when it goes live: run a macro, show or hide a prop, start, stop or reset a timer. |
| [`src/slides/labels.rs`](src/slides/labels.rs) | Slide labels such as Verse 1, the sections they make, and their colors. |
| [`src/text/text_box.rs`](src/text/text_box.rs) | A text box and the text in it: typing, splitting and joining. |
| [`src/text/style.rs`](src/text/style.rs) | How text looks: font, size, color, raised or lowered, alignment and line spacing. |
| [`src/text/effects.rs`](src/text/effects.rs) | What is drawn around letters: an outline and a shadow. |
| [`src/text/spans.rs`](src/text/spans.rs) | Parts of a text box that look different from the rest. |
| [`src/text/families.rs`](src/text/families.rs) | The font families slides use, to carry them in files and purge unused ones. |
| [`src/text/import_lines.rs`](src/text/import_lines.rs) | The text box of a theme that imported text goes into. |
| [`src/text/sources.rs`](src/text/sources.rs) | Text boxes that show a slide's words, or its song's details, instead of their own. |
| [`src/text/song_info.rs`](src/text/song_info.rs) | The lines a Song info text box shows: author, copyright, CCLI song number and license number. |
| [`src/elements/element.rs`](src/elements/element.rs) | Anything that can be on a slide, and what all of it has in common. |
| [`src/elements/shapes.rs`](src/elements/shapes.rs) | Rectangles, ellipses, triangles, stars and hearts, and what an outline is. |
| [`src/elements/line.rs`](src/elements/line.rs) | A line: its points, its arrowheads, and adding and removing points. |
| [`src/elements/curve.rs`](src/elements/curve.rs) | The smooth curve a line takes through its points. |
| [`src/elements/outline.rs`](src/elements/outline.rs) | Reads and changes the outline of any element. |
| [`src/elements/image.rs`](src/elements/image.rs) | A picture on a slide. |
| [`src/elements/video.rs`](src/elements/video.rs) | A video on a slide, where it starts and stops, and the parts it skips. |
| [`src/elements/audio.rs`](src/elements/audio.rs) | A sound on a slide. |
| [`src/elements/live_input.rs`](src/elements/live_input.rs) | A camera, display or sound input on a slide. |
| [`src/elements/crop.rs`](src/elements/crop.rs) | Cutting off the edges of a picture or video. |
| [`src/elements/media.rs`](src/elements/media.rs) | Lists the pictures, videos and sounds that slides use. |
| [`src/transitions.rs`](src/transitions.rs) | How a deck's slides give way to one another: None, Fade, Card, Wipe, Block, Push or Confetti, its time and its direction. |
| [`src/timers.rs`](src/timers.rs) | A timer in the Show tab's quick menu: its name, and the length or time of day it counts down to. |
| [`src/macros/macro_definition.rs`](src/macros/macro_definition.rs) | A macro: its name, symbol, hotkey and blocks. |
| [`src/macros/blocks.rs`](src/macros/blocks.rs) | The blocks a macro is built from, such as actions, conditions and timers. |
| [`src/macros/sharing.rs`](src/macros/sharing.rs) | A macro as it arrives from another library: its prop, screen and macro choices cleared. |
| [`src/macros/variables.rs`](src/macros/variables.rs) | A macro's own variables: their kinds and values, places that take one, and the sides of "is". |
| `mod.rs` in other folders | Only lists the files in its folder. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
