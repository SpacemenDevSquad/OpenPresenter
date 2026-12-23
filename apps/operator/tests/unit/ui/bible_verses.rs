//! The Bible Verses dialog: choosing a translation, typing a search, and
//! clicking and Shift-clicking verses.

use super::support::{click_at, click_named, wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn verse(reference: &str, selected: bool) -> ui::VerseRow {
    ui::VerseRow {
        reference: reference.into(),
        text: "Some words of the verse.".into(),
        selected,
    }
}

fn click_label(ui: &ui::AppWindow, label: &str) {
    let found = ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .unwrap_or_else(|| panic!("{label} is shown"));
    let (corner, size) = (found.absolute_position(), found.size());
    let middle = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), middle, 20);
}

#[test]
fn translations_and_verses_are_chosen_by_clicks_and_shift_clicks() {
    let ui = window(1400.0, 900.0);
    let dialog = ui.global::<ui::BibleVerses>();
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let note = |heard: &Rc<RefCell<Vec<String>>>| {
        let heard = heard.clone();
        move |text: String| heard.borrow_mut().push(text)
    };
    let hear = note(&heard);
    dialog.on_translation_chosen(move |row| hear(format!("translation {row}")));
    let hear = note(&heard);
    dialog.on_verse_clicked(move |row, extend| hear(format!("verse {row} {extend}")));
    let hear = note(&heard);
    dialog.on_verse_searched(move |text: SharedString| hear(format!("search {text}")));
    let hear = note(&heard);
    dialog.on_import(move || hear("import".into()));
    dialog.set_translations(ModelRc::new(VecModel::from(vec![
        ui::VerseTranslationRow {
            kind: 1,
            name: "Downloaded".into(),
            detail: "".into(),
            chosen: false,
        },
        ui::VerseTranslationRow {
            kind: 0,
            name: "Test Bible".into(),
            detail: "English · TST".into(),
            chosen: false,
        },
    ])));
    dialog.set_verses(ModelRc::new(VecModel::from(vec![
        verse("3:16", false),
        verse("3:17", false),
    ])));
    dialog.set_open(true);
    ui.show().expect("shows");
    wait(100);

    // A heading isn't a translation.
    click_label(&ui, "Downloaded");
    click_label(&ui, "Test Bible");
    click_label(&ui, "3:16");
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    click_label(&ui, "3:17");
    ui.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    // The search has the keys when it opens.
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "J".into() });
    wait(20);
    click_named(&ui, "Import…");
    assert_eq!(
        *heard.borrow(),
        ["translation 1", "verse 0 false", "verse 1 true", "search J"],
        "Import… waits for verses to be chosen"
    );
    dialog.set_chosen("John 3:16–17".into());
    wait(20);
    click_named(&ui, "Import…");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("import"));
}
