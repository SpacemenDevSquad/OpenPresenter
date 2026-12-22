//! The Slide tab's sections for a text box come in one order, with CONFIG
//! last.

use super::support::{wait, window};
use crate::ui::{self, Editor};
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;

#[test]
fn a_text_boxs_sections_come_in_order_with_config_last() {
    // A tall window, so every section is laid out.
    let ui = window(1400.0, 4000.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_toolbar_tab(1);
    editor.set_current_slide(0);
    editor.set_selected_kind(0);
    editor.set_selected_count(1);
    editor.set_size_shown(true);
    editor.set_rotation_shown(true);
    let config = ui.global::<ui::ElementConfig>();
    config.set_shown(true);
    config.set_source_shown(true);
    ui.show().expect("shows");
    wait(50);
    let top = |name: &str| {
        ElementHandle::find_by_element_type_name(&ui, name)
            .next()
            .unwrap_or_else(|| panic!("the {name}"))
            .absolute_position()
            .y
    };
    let order = [
        "LayerSection",
        "SizeSection",
        "FontSection",
        "LayoutSection",
        "LetterOutlineSection",
        "ShadowSection",
        "RotationSection",
        "BackgroundSection",
        "OutlineSection",
        "ConfigSection",
    ];
    for pair in order.windows(2) {
        assert!(top(pair[0]) < top(pair[1]), "{} above {}", pair[0], pair[1]);
    }
}
