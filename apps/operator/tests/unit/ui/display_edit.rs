//! Settings → Displays: each display's edit and trash buttons, and the
//! edit dialog for its name and screen.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, DisplayData, Displays};
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_displays_edit_button_opens_its_name_and_screen() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(0);
    let displays = ui.global::<Displays>();
    let projector = DisplayData {
        label: "SHARP DLP PJ".into(),
        name: "Front".into(),
        connected: true,
        screen: 1,
        ..Default::default()
    };
    displays.set_added(Rc::new(VecModel::from(vec![projector])).into());
    let screens: Vec<SharedString> = vec!["Default".into(), "Stage".into()];
    displays.set_screen_names(Rc::new(VecModel::from(screens)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    displays.on_remove(move |label| note.borrow_mut().push(format!("remove {label}")));
    let note = heard.clone();
    let weak = ui.as_weak();
    displays.on_save_edit(move || {
        let ui = weak.upgrade().expect("the window");
        let displays = ui.global::<Displays>();
        note.borrow_mut().push(format!(
            "save {} as {} on {}",
            displays.get_edit_label(),
            displays.get_edit_name(),
            displays.get_edit_screen()
        ));
    });
    ui.show().expect("shows");
    wait(50);
    // The row shows its screen by name, then the two buttons.
    assert!(ElementHandle::find_by_accessible_label(&ui, "Stage").count() > 0);
    let buttons: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "TimerButton").collect();
    assert_eq!(buttons.len(), 2, "edit and remove");
    let middle = |button: &ElementHandle| {
        let (corner, size) = (button.absolute_position(), button.size());
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
    };
    click_at(ui.window(), middle(&buttons[1]), 20);
    click_at(ui.window(), middle(&buttons[0]), 20);
    wait(50);
    assert_eq!(displays.get_edit_label(), "SHARP DLP PJ");
    assert_eq!(displays.get_edit_name(), "Front");
    assert_eq!(displays.get_edit_screen(), 1);
    displays.set_edit_name("Back".into());
    click_named(&ui, "Save");
    assert_eq!(
        *heard.borrow(),
        ["remove SHARP DLP PJ", "save SHARP DLP PJ as Back on 1"]
    );
    // Cancel just closes it.
    click_at(ui.window(), middle(&buttons[0]), 20);
    wait(50);
    click_named(&ui, "Cancel");
    assert_eq!(displays.get_edit_label(), "");
}
