//! The message the operator draws on Linux: its buttons and keys.

use super::support::{click_named, wait, window};
use crate::ui::{AppWindow, MessageDialog};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::Cell;
use std::rc::Rc;

/// Opens a message with these buttons; the answer chosen, -1 before one.
fn open(ui: &AppWindow, buttons: &[&str]) -> Rc<Cell<i32>> {
    let dialog = ui.global::<MessageDialog>();
    let labels: Vec<SharedString> = buttons.iter().map(|&label| label.into()).collect();
    dialog.set_buttons(ModelRc::new(VecModel::from(labels)));
    dialog.set_title("Unsaved changes".into());
    dialog.set_text("Save the changes to this presentation first?".into());
    dialog.set_warning(true);
    dialog.set_open(true);
    let answered = Rc::new(Cell::new(-1));
    let heard = answered.clone();
    dialog.on_answer(move |answer| heard.set(answer));
    ui.show().expect("shows");
    wait(50);
    answered
}

/// How far from the left the button with this name is.
fn left_of(ui: &AppWindow, name: &str) -> f32 {
    ElementHandle::find_by_accessible_label(ui, name)
        .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .map(|element| element.absolute_position().x)
        .unwrap_or_else(|| panic!("no {name} button"))
}

fn press(ui: &AppWindow, key: Key) {
    let text: SharedString = key.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(10);
}

#[test]
fn each_button_answers_with_its_place_and_the_first_is_on_the_right() {
    let ui = window(1400.0, 900.0);
    let answered = open(&ui, &["Save", "Don't Save", "Cancel"]);
    assert!(left_of(&ui, "Save") > left_of(&ui, "Don't Save"));
    assert!(left_of(&ui, "Don't Save") > left_of(&ui, "Cancel"));
    click_named(&ui, "Don't Save");
    assert_eq!(answered.get(), 1);
    click_named(&ui, "Save");
    assert_eq!(answered.get(), 0);
}

#[test]
fn return_chooses_the_first_button_and_escape_the_last() {
    let ui = window(1400.0, 900.0);
    let answered = open(&ui, &["Replace", "Cancel"]);
    press(&ui, Key::Escape);
    assert_eq!(answered.get(), 1);
    press(&ui, Key::Return);
    assert_eq!(answered.get(), 0);
}
