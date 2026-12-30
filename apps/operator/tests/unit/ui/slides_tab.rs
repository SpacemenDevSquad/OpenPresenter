//! Edit → Slides: renaming the deck in DECK OPTIONS.

use super::support::{click_at, wait, window};
use crate::ui::{self, AppWindow, Editor};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

fn press(ui: &AppWindow, key: impl Into<SharedString>) {
    let text = key.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

#[test]
fn typing_a_name_renames_the_deck() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_toolbar_tab(0);
    editor.set_current_slide(0);
    editor.set_deck_title("Old".into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    editor.on_rename_deck(move |title| note.borrow_mut().push(title.to_string()));
    ui.show().expect("shows");
    wait(50);
    let field = ElementHandle::find_by_element_type_name(&ui, "SlidesTab")
        .next()
        .expect("the Slides tab")
        .query_descendants()
        .match_predicate(|element| element.accessible_value().as_deref() == Some("Old"))
        .find_first()
        .expect("the Name field");
    let (corner, size) = (field.absolute_position(), field.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        20,
    );
    press(&ui, Key::End);
    for letter in " Hymn".chars() {
        press(&ui, letter.to_string());
    }
    press(&ui, Key::Return);
    assert_eq!(heard.borrow().first().map(String::as_str), Some("Old Hymn"));
}
