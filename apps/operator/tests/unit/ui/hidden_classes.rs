//! A screen's Hide slide content by type and by class, in the Overlays tab
//! (ADR-0010).

use super::support::{click_at, wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_screen_hides_by_type_and_by_a_list_of_classes() {
    let ui = window(1400.0, 1200.0);
    ui.global::<ui::Navigation>().set_current_tab(2);
    let editor = ui.global::<ui::Editor>();
    editor.set_overlay_section(2);
    editor.set_current_design(0);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    editor.on_add_design_hidden_class(move |class| note.borrow_mut().push(format!("add {class}")));
    let note = heard.clone();
    editor
        .on_remove_design_hidden_class(move |row| note.borrow_mut().push(format!("delete {row}")));
    let note = heard.clone();
    editor.on_set_design_hide_by_class(move |on| note.borrow_mut().push(format!("by class {on}")));
    ui.show().expect("shows");
    wait(50);
    let found = |label: &str| ElementHandle::find_by_accessible_label(&ui, label).next();
    assert!(found("Hide slide content by type").is_some());
    let by_class = found("Hide slide content by class").expect("the class checkbox");
    assert!(
        found("Class name").is_none(),
        "the list shows once it's checked"
    );
    let (corner, size) = (by_class.absolute_position(), by_class.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 8.0, corner.y + size.height / 2.0),
        20,
    );
    wait(50);
    // Typed and Enter: added.
    let field = ElementHandle::find_by_element_type_name(&ui, "TextField")
        .find(|field| field.accessible_placeholder_text().as_deref() == Some("Class name"))
        .expect("the class name field");
    let (corner, size) = (field.absolute_position(), field.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        20,
    );
    for text in ["l", "t", "\n"] {
        let text: SharedString = text.into();
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        wait(20);
    }
    // What Rust keeps: two classes; the second one's trash deletes it.
    let classes: Vec<SharedString> = vec!["lower third".into(), "lt".into()];
    editor.set_design_hidden_classes(Rc::new(VecModel::from(classes)).into());
    wait(50);
    let trash = ElementHandle::find_by_element_type_name(&ui, "TimerButton")
        .last()
        .expect("a delete button");
    let (corner, size) = (trash.absolute_position(), trash.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        20,
    );
    assert_eq!(*heard.borrow(), ["by class true", "add lt", "delete 1"]);
}
