//! Settings → Library → Categories: a box like Settings → Timers'.

use super::support::{wait, window};
use crate::ui::{self, CategoryRow, Library, QuickTimers, TimerEntry};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn categories(count: usize) -> slint::ModelRc<CategoryRow> {
    let rows: Vec<CategoryRow> = (0..count)
        .map(|index| CategoryRow {
            id: index as i32 + 7,
            name: format!("Category {index}").into(),
            details: "2 decks".into(),
        })
        .collect();
    Rc::new(VecModel::from(rows)).into()
}

#[test]
fn categories_are_renamed_and_deleted_in_a_box_as_wide_as_the_timers() {
    // Tall enough to show both sections.
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let library = ui.global::<Library>();
    library.set_categories(categories(1));
    let timer = TimerEntry {
        name: "Sermon".into(),
        time: "30:00".into(),
        running: false,
    };
    ui.global::<QuickTimers>()
        .set_entries(Rc::new(VecModel::from(vec![timer])).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    library.on_rename_category(move |id| note.borrow_mut().push(format!("rename {id}")));
    let note = heard.clone();
    library.on_delete_category(move |id| note.borrow_mut().push(format!("delete {id}")));
    ui.show().expect("shows");
    wait(50);
    let section = || {
        ElementHandle::find_by_element_type_name(&ui, "LibraryOptions")
            .next()
            .expect("the Library section")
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
    button("Rename").invoke_accessible_default_action();
    button("Delete").invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), ["rename 7", "delete 7"]);
    // The same right edge as the timers' box: the bins line up.
    let timers_bin = ElementHandle::find_by_element_type_name(&ui, "TimerOptions")
        .next()
        .expect("the Timers section")
        .query_descendants()
        .match_predicate(|element| element.accessible_label().as_deref() == Some("Delete"))
        .find_first()
        .expect("a timer's bin");
    let (left, right) = (
        button("Delete").absolute_position().x - section().absolute_position().x,
        timers_bin.absolute_position().x
            - ElementHandle::find_by_element_type_name(&ui, "TimerOptions")
                .next()
                .expect("the Timers section")
                .absolute_position()
                .x,
    );
    assert!((left - right).abs() < 0.5, "{left} and {right}");
    library.set_categories(categories(3));
    wait(50);
    // A thin line between each two rows, none above the first.
    let lines = section()
        .query_descendants()
        .match_predicate(|element| element.size().height == 1.0 && element.size().width > 300.0)
        .find_all();
    assert_eq!(lines.len(), 2);
    // Many categories scroll inside the box: the section stays its height.
    let one = section().size().height;
    library.set_categories(categories(30));
    wait(50);
    assert_eq!(section().size().height, one);
}
