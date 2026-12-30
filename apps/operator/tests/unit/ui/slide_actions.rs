//! Edit → Slides → SLIDE ACTIONS (ADR-0005): adding a trigger from the
//! library's list, and deleting one.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, SlideActions, TriggerRow};
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn names(list: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        list.iter()
            .map(|name| SharedString::from(*name))
            .collect::<Vec<_>>(),
    ))
}

#[test]
fn a_trigger_is_added_from_the_menu_and_deleted() {
    // Tall enough for the whole Slides tab.
    let ui = window(1400.0, 1600.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<ui::Editor>();
    editor.set_toolbar_tab(0);
    editor.set_current_slide(0);
    let triggers = ui.global::<SlideActions>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    let window_handle = ui.as_weak();
    triggers.on_opened(move || {
        note.borrow_mut().push("opened".to_owned());
        let ui = window_handle.upgrade().expect("the window");
        let triggers = ui.global::<SlideActions>();
        triggers.set_macros(names(&["Walk-in"]));
        triggers.set_props(names(&["Logo", "Lower third"]));
    });
    let note = heard.clone();
    triggers.on_add(move |kind, index| note.borrow_mut().push(format!("add {kind} {index}")));
    let note = heard.clone();
    triggers.on_remove(move |row| note.borrow_mut().push(format!("remove {row}")));
    ui.show().expect("shows");
    wait(50);
    let found = |label: &str| ElementHandle::find_by_accessible_label(&ui, label).next();
    assert!(found("Delete").is_none(), "no triggers yet");

    click_named(&ui, "+ Add Trigger");
    wait(50);
    // The pop-out's places are measured from its own corner, just under
    // the button.
    let button = ElementHandle::find_by_element_type_name(&ui, "AddTriggerButton")
        .next()
        .expect("the button");
    let row = found("Lower third").expect("the menu lists the props");
    let (corner, inside) = (button.absolute_position(), row.absolute_position());
    click_at(
        ui.window(),
        LogicalPosition::new(
            corner.x + inside.x + 40.0,
            corner.y + button.size().height + 4.0 + inside.y + row.size().height / 2.0,
        ),
        20,
    );
    wait(50);
    assert!(found("Lower third").is_none(), "the menu closed");

    triggers.set_rows(ModelRc::new(VecModel::from(vec![
        TriggerRow {
            kind: 0,
            name: "Walk-in".into(),
            missing: false,
            does: 0,
        },
        TriggerRow {
            kind: 1,
            name: "Lower third".into(),
            missing: false,
            does: 0,
        },
    ])));
    wait(50);
    let deletes: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Delete").collect();
    assert_eq!(deletes.len(), 2);
    let (corner, size) = (deletes[1].absolute_position(), deletes[1].size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        20,
    );
    assert_eq!(*heard.borrow(), ["opened", "add 1 1", "remove 1"]);
}
