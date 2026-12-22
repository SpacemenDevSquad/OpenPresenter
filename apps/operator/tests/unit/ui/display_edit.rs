//! Settings → Displays: each display's edit and trash buttons, and the
//! edit dialog for its name and screen.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, DisplayData, Displays, EditOutput};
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
    // The row shows no screen name, only the two buttons.
    assert_eq!(
        ElementHandle::find_by_accessible_label(&ui, "Stage").count(),
        0
    );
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

#[test]
fn the_edit_dialog_splits_a_display_and_picks_an_output() {
    let ui = window(1400.0, 900.0);
    let displays = ui.global::<Displays>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    displays.on_split_horizontally(move || note.borrow_mut().push("columns".to_string()));
    let note = heard.clone();
    displays.on_split_vertically(move || note.borrow_mut().push("rows".to_string()));
    let note = heard.clone();
    displays.on_select_output(move |index, range, toggle| {
        note.borrow_mut()
            .push(format!("pick {index} {range} {toggle}"));
    });
    displays.set_edit_title("Splitter".into());
    displays.set_edit_label("SPLITTER".into());
    ui.show().expect("shows");
    wait(50);
    // Unsplit: one box, the display's screen, nothing to remove.
    assert_eq!(
        ElementHandle::find_by_accessible_label(&ui, "Output name").count(),
        0
    );
    click_named(&ui, "Split horizontally");
    click_named(&ui, "Split vertically");
    let removes: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Remove column").collect();
    assert_eq!(removes[0].accessible_enabled(), Some(false));
    // The controller answers with a 2×2 split.
    let output = |column, row, on| EditOutput {
        column,
        row,
        name: format!("Splitter [Output {}]", row * 2 + column + 1).into(),
        on,
        selected: column == 0 && row == 0,
    };
    let outputs = vec![
        output(0, 0, true),
        output(1, 0, true),
        output(0, 1, true),
        output(1, 1, false),
    ];
    displays.set_edit_columns(2);
    displays.set_edit_rows(2);
    displays.set_edit_outputs(Rc::new(VecModel::from(outputs)).into());
    wait(50);
    assert_eq!(removes[0].accessible_enabled(), Some(true));
    assert!(ElementHandle::find_by_accessible_label(&ui, "Output name").count() > 0);
    click_named(&ui, "Output 4");
    assert!(ElementHandle::find_by_accessible_label(&ui, "On").count() > 0);
    assert_eq!(*heard.borrow(), ["columns", "rows", "pick 3 false false"]);
}
