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

/// Clicks the middle of an element.
fn click_element(ui: &AppWindow, element: &ElementHandle) {
    let (corner, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), position, 20);
}

#[test]
fn stored_media_is_chosen_from_a_list_or_imported() {
    use crate::ui::{MediaDialog, StoredEntry};
    use slint::platform::WindowEvent;
    use slint::{ModelRc, VecModel};
    let ui = window(1400.0, 1100.0);
    let dialog = ui.global::<MediaDialog>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let chosen = heard.clone();
    dialog.on_chosen(move |index| chosen.borrow_mut().push(format!("chose {index}")));
    let imported = heard.clone();
    dialog.on_import(move || imported.borrow_mut().push("import".into()));
    let searched = heard.clone();
    dialog.on_searched(move |text| searched.borrow_mut().push(format!("search {text}")));
    ui.show().expect("shows");

    // Pictures and videos: tiles, three in a row, three rows showing.
    dialog.set_tiles(true);
    dialog.set_entries(ModelRc::new(VecModel::from(vec![
        StoredEntry::default();
        12
    ])));
    dialog.set_open(true);
    wait(20);
    let cells: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Picture").collect();
    assert_eq!(cells.len(), 12);
    // The fourth starts the second row.
    assert!(cells[3].absolute_position().y > cells[0].absolute_position().y);
    assert_eq!(
        cells[3].absolute_position().x,
        cells[0].absolute_position().x
    );
    assert!(cells[0].size().width >= 190.0, "tiles are large");
    let scroller = ElementHandle::find_by_element_type_name(&ui, "ScrollView")
        .find(|view| view.size().width > 600.0)
        .expect("the grid scrolls");
    let row = cells[3].absolute_position().y - cells[0].absolute_position().y;
    let visible_rows = scroller.size().height / row;
    assert!(
        (visible_rows - 3.0).abs() < 0.01,
        "{visible_rows} rows show"
    );
    click_element(&ui, &cells[5]);

    // The search box has the keys at once.
    for key in ["b", "e"] {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    }
    wait(20);

    // Sounds: their names.
    dialog.set_tiles(false);
    let entry = |name: &str| StoredEntry {
        name: name.into(),
        detail: "0:30".into(),
        ..StoredEntry::default()
    };
    dialog.set_entries(ModelRc::new(VecModel::from(vec![
        entry("Welcome.mp3"),
        entry("Bells.mp3"),
    ])));
    wait(20);
    click_named(&ui, "Bells.mp3");

    // Nothing matches: says so.
    dialog.set_entries(ModelRc::new(VecModel::from(Vec::<StoredEntry>::new())));
    wait(20);
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Nothing found")
            .next()
            .is_some()
    );
    click_named(&ui, "Import from Files…");
    assert_eq!(
        *heard.borrow(),
        ["chose 5", "search b", "search be", "chose 1", "import"]
    );
}
