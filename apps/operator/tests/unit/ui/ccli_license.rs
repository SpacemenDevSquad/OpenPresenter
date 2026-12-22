//! Settings → Deck → CCLI license #, and the Config section's Song info
//! choice.

use super::support::{click_at, wait, window};
use crate::ui::{self, AppWindow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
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
fn the_license_number_typed_is_sent() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_settings(1);
    let deck = ui.global::<ui::DeckSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    deck.on_set_ccli_license(move |text| note.borrow_mut().push(text.to_string()));
    ui.show().expect("shows");
    wait(50);
    let field = ElementHandle::find_by_element_type_name(&ui, "DeckOptions")
        .next()
        .expect("the Deck section")
        .query_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_first()
        .expect("the license field");
    let (corner, size) = (field.absolute_position(), field.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        50,
    );
    for digit in ["1", "2", "3"] {
        press(&ui, digit);
    }
    press(&ui, Key::Return);
    assert_eq!(heard.borrow().first().map(String::as_str), Some("123"));
}
