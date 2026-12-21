//! Settings → Timers: the Show tab's timers, in a box that scrolls.

use super::support::{click_at, wait, window};
use crate::ui::{self, QuickTimers, TimerEntry};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, LogicalPosition, VecModel};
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
    button("Edit").invoke_accessible_default_action();
    button("Delete").invoke_accessible_default_action();
    let plus = section()
        .query_descendants()
        .match_type_name("IconButton")
        .find_first()
        .expect("the + button");
    let (corner, size) = (plus.absolute_position(), plus.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        20,
    );
    wait(20);
    assert_eq!(*heard.borrow(), ["edit 0", "delete 0", "add"]);
    // Many timers scroll inside the box: the section stays its height.
    let one = section().size().height;
    quick_timers.set_entries(timers(30));
    wait(50);
    assert_eq!(section().size().height, one);
}
