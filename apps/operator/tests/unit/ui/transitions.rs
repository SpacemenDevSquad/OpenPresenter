//! The Slide tab's TRANSITION section: a slide's own transition.

use super::support::{wait, window};
use crate::ui::{self, Editor};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_override_box_shows_the_slides_own_transition() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_current_slide(0);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    editor.on_set_slide_transition_on(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    let section = || {
        ElementHandle::find_by_element_type_name(&ui, "SlideTransitionSection")
            .next()
            .expect("the TRANSITION section")
    };
    // Ticking the box asks for the override; nothing else shows until the
    // controller says the slide has one.
    let start = section().size().height;
    let boxes: Vec<_> =
        ElementHandle::find_by_accessible_label(&ui, "Override deck transitions for this slide")
            .filter(|element| element.accessible_role() == Some(AccessibleRole::Checkbox))
            .collect();
    assert_eq!(boxes.len(), 1, "one box");
    boxes[0].invoke_accessible_default_action();
    wait(50);
    assert_eq!(*heard.borrow(), [true]);
    // Each row shown makes the section taller: the kind, then its time,
    // then its direction.
    editor.set_slide_transition(0);
    wait(50);
    let kind = section().size().height;
    assert!(kind > start + 20.0, "{kind} after {start}");
    editor.set_slide_transition(1);
    wait(50);
    let time = section().size().height;
    assert!(time > kind + 20.0, "{time} after {kind}");
    editor.set_slide_transition(5);
    wait(50);
    let direction = section().size().height;
    assert!(direction > time + 20.0, "{direction} after {time}");
    // Cleared: back to just the box.
    editor.set_slide_transition_on(false);
    wait(50);
    assert_eq!(section().size().height, start);
}
