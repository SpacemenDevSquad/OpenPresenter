//! Sizes people set by dragging, kept between runs: the sidebars' widths
//! (ADR-0020), how many slides go in a row on Show, and Reflow's text.

use crate::controller::Controller;
use crate::ui::Sizes;
use slint::ComponentHandle;

/// A size: its setting, and how to read and set it in the window.
type Size = (&'static str, fn(&Sizes) -> f32, fn(&Sizes, f32));

/// Every size, in points (or slides).
const SIZES: [Size; 7] = [
    (
        "sidebars.show_left",
        |sizes| sizes.get_show_left(),
        |sizes, width| sizes.set_show_left(width),
    ),
    (
        "sidebars.show_right",
        |sizes| sizes.get_show_right(),
        |sizes, width| sizes.set_show_right(width),
    ),
    (
        "sidebars.edit_left",
        |sizes| sizes.get_edit_left(),
        |sizes, width| sizes.set_edit_left(width),
    ),
    (
        "sidebars.edit_right",
        |sizes| sizes.get_edit_right(),
        |sizes, width| sizes.set_edit_right(width),
    ),
    (
        "sidebars.macros_left",
        |sizes| sizes.get_macros_left(),
        |sizes, width| sizes.set_macros_left(width),
    ),
    (
        "show.slides_in_row",
        |sizes| sizes.get_slides_in_row() as f32,
        |sizes, slides| sizes.set_slides_in_row(slides.round() as i32),
    ),
    (
        "reflow.text_size",
        |sizes| sizes.get_reflow_text(),
        |sizes, size| sizes.set_reflow_text(size),
    ),
];

impl Controller {
    /// Gives the window the sizes of last time. Those never changed keep
    /// the window's own.
    pub(crate) fn restore_sizes(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let sizes = ui.global::<Sizes>();
        for (key, _, set) in SIZES {
            let saved = database.setting(key).ok().flatten();
            // The window keeps it within what fits.
            if let Some(size) = saved
                .and_then(|text| text.parse::<f32>().ok())
                .filter(|size| size.is_finite() && *size > 0.0)
            {
                set(&sizes, size);
            }
        }
    }

    /// A sidebar's edge or a size slider was let go.
    pub fn sizes_changed(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let sizes = ui.global::<Sizes>();
        for (key, get, _) in SIZES {
            if let Err(error) = database.set_setting(key, &get(&sizes).round().to_string()) {
                tracing::warn!(%error, "couldn't save a size");
            }
        }
    }
}
