//! Settings → Timers: the Show tab's timers, in a box that scrolls.

use super::support::{wait, window};
use crate::ui::{self, QuickTimers, TimerEntry};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn timers(count: usize) -> slint::ModelRc<TimerEntry> {
    let entries: Vec<TimerEntry> = (0..count)
        .map(|index| TimerEntry {
            name: format!("Timer {index}").into(),
            time: "5:00".into(),
            running: false,
        })
        .collect();
    Rc::new(VecModel::from(entries)).into()
}

#[test]
fn timers_are_made_changed_and_deleted_in_a_box_of_fixed_height() {
    // Tall enough to show the section (ones scrolled out of sight aren't
    // found).
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let quick_timers = ui.global::<QuickTimers>();
    quick_timers.set_entries(timers(1));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    quick_timers.on_edit(move |row| note.borrow_mut().push(format!("edit {row}")));
    let note = heard.clone();
    quick_timers.on_delete(move |row| note.borrow_mut().push(format!("delete {row}")));
    let note = heard.clone();
    quick_timers.on_add(move || note.borrow_mut().push("add".into()));
    ui.show().expect("shows");
    wait(50);
    let section = || {
        ElementHandle::find_by_element_type_name(&ui, "TimerOptions")
            .next()
            .expect("the Timers section")
    };
    let button = |label: &'static str| {
        section()
            .query_descendants()
            .match_predicate(move |element| {
                element.accessible_role() == Some(AccessibleRole::Button)
                    && element.accessible_label().as_deref() == Some(label)
            })
            .find_first()
            .unwrap_or_else(|| panic!("the {label} button"))
    };
    // The time, the pencil and the bin are evenly spaced: each symbol is
    // 16 px wide in the middle of its 28 px button.
    let time = section()
        .query_descendants()
        .match_predicate(|element| element.accessible_label().as_deref() == Some("5:00"))
        .find_first()
        .expect("the time");
    let (edit, delete) = (button("Edit"), button("Delete"));
    let time_end = time.absolute_position().x + time.size().width;
    let pencil = edit.absolute_position().x + 6.0;
    let bin = delete.absolute_position().x + 6.0;
    let first_gap = pencil - time_end;
    let second_gap = bin - (pencil + 16.0);
    assert!(
        (first_gap - second_gap).abs() < 0.5,
        "{first_gap} then {second_gap}"
    );
    button("Edit").invoke_accessible_default_action();
    button("Delete").invoke_accessible_default_action();
    assert!(
        button("Create New Timer").absolute_position().y < edit.absolute_position().y,
        "the button is above the list"
    );
    button("Create New Timer").invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), ["edit 0", "delete 0", "add"]);
    quick_timers.set_entries(timers(3));
    wait(50);
    // A thin line between each two rows, none above the first.
    let lines = section()
        .query_descendants()
        .match_predicate(|element| element.size().height == 1.0 && element.size().width > 300.0)
        .find_all();
    assert_eq!(lines.len(), 2);
    // Many timers scroll inside the box: the section stays its height.
    let one = section().size().height;
    quick_timers.set_entries(timers(30));
    wait(50);
    assert_eq!(section().size().height, one);
}
