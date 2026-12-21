//! The editor's "Nothing to edit yet" text stays between the sidebars.

use super::support::{wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;

const PLACEHOLDER: &str = "Nothing to edit yet.\nOpen a presentation, add a deck from the library,\nor click a library deck to open it.";

#[test]
fn the_placeholder_stays_inside_a_narrow_canvas() {
    // The Edit tab, then the Overlays tab, in a window too narrow for
    // the text's longest line.
    let ui = window(760.0, 600.0);
    ui.show().expect("shows");
    for tab in [1, 2] {
        ui.global::<ui::Navigation>().set_current_tab(tab);
        wait(50);
        let canvas = ElementHandle::find_by_element_type_name(&ui, "EditorCanvas")
            .next()
            .expect("the canvas");
        let text = ElementHandle::find_by_accessible_label(&ui, PLACEHOLDER)
            .next()
            .expect("the placeholder");
        let (left, right) = (
            canvas.absolute_position().x,
            canvas.absolute_position().x + canvas.size().width,
        );
        let start = text.absolute_position().x;
        let end = start + text.size().width;
        assert!(
            start >= left && end <= right,
            "tab {tab}: text {start}..{end}, canvas {left}..{right}"
        );
    }
}
