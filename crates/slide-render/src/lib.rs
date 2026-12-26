//! # OpenPresenter slide renderer
//!
//! Turns a slide into an RGBA image.
//!
//! This is the heart of OpenPresenter's speed strategy: **draw once, show many
//! times.** Each slide is laid out and drawn a single time on the CPU. The
//! output engine uploads the result to the GPU and simply displays (or
//! crossfades) the cached texture after that. The operator window shows
//! scaled-down copies of the same images as previews, and the slide editor
//! shows a larger one.
//!
//! ## Boundaries
//!
//! - Input: `model` types. Output: an image buffer.
//! - No windowing, no GPU, no UI. This keeps it fast to test with snapshot
//!   tests (render to PNG, compare against a known-good copy).
//!
//! ## How it works
//!
//! - A slide is designed at its [`SlideSize`](model::SlideSize). It is scaled to fit the
//!   image, and if the shapes differ, the rest is black bars (ADR-0005).
//! - Elements are drawn back to front into a `tiny-skia` pixmap and clipped
//!   to the slide. A [`TextBox`](model::TextBox) is laid out with `cosmic-text` in its own
//!   style, centered top to bottom in its box; at a fixed size long lines wrap
//!   and too much text overflows evenly above and below. A
//!   [`Rectangle`](model::Rectangle) is filled, then outlined inside its
//!   frame (solid, dashed or dotted, with rounded corners); an
//!   [`Ellipse`](model::Ellipse) the same, as an oval filling its frame,
//!   and a [`Shape`](model::Shape) as a triangle, star or heart filling
//!   its frame (ADR-0005). A [`Line`](model::Line) goes smoothly through its
//!   points, with arrowheads if it has them.
//! - **Around letters** (ADR-0005): a shadow, then an outline, then the
//!   letters on top. Both can reach past the box.
//! - **Autosize:** the largest whole size at which the text fits its box,
//!   preferring to keep typed lines unwrapped (ADR-0005).
//! - **Fonts:** a set of OFL fonts ([`BUNDLED_FAMILIES`]) is read from one
//!   fonts folder shared with the other program ([`bundled_fonts_dir`]).
//!   System fonts, and the library's fonts folder (fonts that came inside
//!   files, [`set_added_fonts_folder`]), are loaded only when a slide asks
//!   for a family that isn't bundled; the folder is looked at again when it
//!   changes. A family that can't be found is drawn in
//!   [`DEFAULT_FAMILY`]. Slides that only use bundled fonts look identical
//!   on every machine.

mod added_fonts;
mod carried_fonts;
mod element_alone;
mod moving_layers;
mod placeholders;
mod placement;
mod renderer;
mod shapes;
mod text;

pub use added_fonts::font_files_in;
pub use carried_fonts::carry::{FontsToCarry, fonts_to_carry};
pub use carried_fonts::index::{
    font_file_families, forget_removed_fonts, missing_families, warm_font_index,
};
pub use fonts::{
    BUNDLED_FAMILIES, DEFAULT_FAMILY, added_fonts_folder, bundled_files_of, bundled_font_files,
    bundled_fonts_dir, is_bundled, set_added_fonts_folder,
};
pub use images::ImageSource;
pub use moving_layers::{LayerDraw, MovingLayers};
pub use placement::Placement;
pub use renderer::{RenderError, RenderedSlide, SlideRenderer};
pub use shapes::line::line_commands;
pub use text::carets::{Caret, CaretLine, TextGeometry};
pub use text::families::{FontFamily, font_families, nearest_weight};

mod fonts;

mod images;

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
