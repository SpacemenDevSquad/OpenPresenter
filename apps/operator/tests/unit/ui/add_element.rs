//! The Add Element pop-out.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, AppWindow, Editor};
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::RefCell;
use std::rc::Rc;

/// How many rows of the pop-out show.
fn rows(ui: &AppWindow) -> usize {
    ElementHandle::find_by_element_type_name(ui, "AddRow").count()
}

/// Clicks a row of the pop-out, whose places are measured from its own
/// corner: just under the button.
fn click_row(ui: &AppWindow, name: &str) {
    let find = |name: &str| {
        ElementHandle::find_by_accessible_label(ui, name)
            .next()
            .unwrap_or_else(|| panic!("{name} shows"))
    };
    let (button, row) = (find("+ Add Element"), find(name));
    let (corner, inside) = (button.absolute_position(), row.absolute_position());
    let position = LogicalPosition::new(
        corner.x + inside.x + 40.0,
        corner.y + button.size().height + 4.0 + inside.y + row.size().height / 2.0,
    );
    click_at(ui.window(), position, 20);
}

#[test]
fn choosing_an_element_or_clicking_beside_closes_the_popout() {
    let ui = window(1400.0, 1100.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_current_slide(0);
    let added = Rc::new(RefCell::new(Vec::new()));
    let heard = added.clone();
    editor.on_add_element(move |kind| heard.borrow_mut().push(kind));
    ui.show().expect("shows");
    wait(50);
    let names = [
        ("Text Box", 0),
        ("Image", 2),
        ("Video", 4),
        ("Audio", 5),
        ("Live Input", 9),
        ("Rectangle", 1),
        ("Circle", 3),
        ("Triangle", 6),
        ("Star", 7),
        ("Heart", 8),
        ("Line", 12),
    ];
    for (name, kind) in names {
        click_named(&ui, "+ Add Element");
        assert_eq!(rows(&ui), names.len(), "open");
        click_row(&ui, name);
        assert_eq!(added.borrow_mut().pop(), Some(kind), "{name}");
        assert_eq!(rows(&ui), 0, "closed after {name}");
    }
    click_named(&ui, "+ Add Element");
    click_at(ui.window(), LogicalPosition::new(500.0, 850.0), 20);
    assert_eq!(rows(&ui), 0, "closed by a click beside it");
    assert!(added.borrow().is_empty());
}
