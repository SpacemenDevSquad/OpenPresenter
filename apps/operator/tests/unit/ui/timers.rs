//! The Show tab's Timers, and the window that makes one.

use super::support::{click_named, window};
use crate::ui::{self, TimerEntry};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_timer_row_starts_and_stops_its_own_timer() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_side_tab(2);
    let timers = ui.global::<ui::QuickTimers>();
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(false));
    timers.on_opened({
        let opened = opened.clone();
        move || *opened.borrow_mut() = true
    });
    timers.on_start_stop({
        let clicked = clicked.clone();
        move |row| clicked.borrow_mut().push(("start-stop", row))
    });
    timers.set_entries(
        Rc::new(VecModel::from(vec![
            TimerEntry {
                name: "Walk-in".into(),
                time: "10:30 AM".into(),
                running: false,
            },
            TimerEntry {
                name: "Sermon".into(),
                time: "24:59".into(),
                running: true,
            },
        ]))
        .into(),
    );
    ui.show().expect("shows");
    assert!(*opened.borrow(), "the list asks for the timers");
    click_named(&ui, "Start");
    click_named(&ui, "Stop");
    assert_eq!(*clicked.borrow(), [("start-stop", 0), ("start-stop", 1)]);
}

#[test]
fn the_timer_window_keeps_what_was_typed() {
    let ui = window(1400.0, 900.0);
    let timers = ui.global::<ui::QuickTimers>();
    let done = Rc::new(RefCell::new(0));
    timers.on_dialog_done({
        let done = done.clone();
        move || *done.borrow_mut() += 1
    });
    timers.set_dialog_button("Create".into());
    timers.set_dialog_open(true);
    ui.show().expect("shows");
    let drop_downs = || {
        i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "DropDown").count()
    };
    let for_a_length = drop_downs();
    timers.set_dialog_kind(1);
    assert_eq!(drop_downs(), for_a_length + 1, "a time of day has AM / PM");
    timers.set_dialog_problem("Type a time, such as 10:30.".into());
    click_named(&ui, "Create");
    assert_eq!(*done.borrow(), 1);
}
