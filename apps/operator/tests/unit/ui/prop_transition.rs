//! A prop's transition in the Overlays tab (ADR-0014): time and direction
//! only for the kinds that use them.

use super::support::{wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;

#[test]
fn a_props_transition_shows_time_and_direction_only_when_they_apply() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(2);
    let editor = ui.global::<ui::Editor>();
    editor.set_overlay_section(0);
    editor.set_current_design(0);
    ui.show().expect("shows");
    // Each row shown makes the PROP section taller.
    let height = || {
        ElementHandle::find_by_element_type_name(&ui, "DesignSection")
            .next()
            .expect("the PROP section")
            .size()
            .height
    };
    editor.set_prop_transition(0);
    wait(50);
    let none = height();
    // Fade: a time, no direction.
    editor.set_prop_transition(1);
    wait(50);
    let fade = height();
    assert!(fade > none + 20.0, "{fade} after {none}");
    // Card, Wipe and Push: a direction too.
    for kind in [2, 3, 4] {
        editor.set_prop_transition(kind);
        wait(50);
        assert!(height() > fade + 20.0, "kind {kind} has a direction");
    }
    // Confetti: a time, no direction.
    editor.set_prop_transition(5);
    wait(50);
    assert_eq!(height(), fade, "Confetti has no direction");
}

#[test]
fn a_screen_overrides_slide_transitions_once_its_box_is_ticked() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(2);
    let editor = ui.global::<ui::Editor>();
    editor.set_overlay_section(2);
    editor.set_current_design(0);
    let ticked = std::rc::Rc::new(std::cell::Cell::new(None));
    let note = ticked.clone();
    editor.on_set_screen_transition_on(move |on| note.set(Some(on)));
    ui.show().expect("shows");
    wait(50);
    let height = || {
        ElementHandle::find_by_element_type_name(&ui, "DesignSection")
            .next()
            .expect("the SCREEN section")
            .size()
            .height
    };
    let off = height();
    let checkbox = ElementHandle::find_by_accessible_label(&ui, "Override slide transitions")
        .next()
        .expect("the box");
    checkbox.invoke_accessible_default_action();
    assert_eq!(ticked.get(), Some(true));
    // The transition, a time, and (Card) a direction.
    editor.set_screen_transition(2);
    wait(50);
    assert!(height() > off + 60.0, "{} after {off}", height());
}
