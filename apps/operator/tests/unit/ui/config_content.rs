//! Config → Content: a timer's and the time's settings show only for
//! them, and the overtime color only for a timer that keeps counting.

use super::support::{wait, window};
use crate::ui::{self, Editor, ElementConfig};
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;

#[test]
fn timer_and_time_settings_show_only_when_chosen() {
    let ui = window(1400.0, 2000.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_toolbar_tab(1);
    editor.set_current_slide(0);
    editor.set_selected_kind(0);
    editor.set_selected_count(1);
    let config = ui.global::<ElementConfig>();
    config.set_shown(true);
    config.set_source_shown(true);
    ui.show().expect("shows");
    let height = || {
        ElementHandle::find_by_element_type_name(&ui, "ConfigSection")
            .next()
            .expect("the Config section")
            .size()
            .height
    };
    let label = |text: &str| ElementHandle::find_by_accessible_label(&ui, text).count();
    config.set_source(0);
    wait(50);
    let standard = height();
    assert_eq!(label("Show seconds"), 0);
    // A timer: its menu; the overtime box only if it keeps counting.
    config.set_source(4);
    wait(50);
    let timer = height();
    assert!(timer > standard + 20.0, "{timer} after {standard}");
    assert_eq!(label("Overtime color"), 0);
    config.set_overtime_shown(true);
    wait(50);
    assert!(label("Overtime color") > 0);
    config.set_overtime_on(true);
    wait(50);
    assert!(height() > timer + 40.0, "the box and its color");
    // The time: zone, format and seconds.
    config.set_source(5);
    wait(50);
    assert!(label("Show seconds") > 0);
    assert_eq!(label("Overtime color"), 0);
    assert!(height() > timer + 40.0);
}
