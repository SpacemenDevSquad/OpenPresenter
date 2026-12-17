//! Settings → Library, and the pop-up while the library is copied.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{BackupSettings, Library, Navigation, ProgressDialog, RestoreDialog};
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn the_library_folder_is_reset_only_if_another_was_chosen() {
    let ui = window(1200.0, 900.0);
    ui.global::<Navigation>().set_current_tab(3);
    let library = ui.global::<Library>();
    let reset = Rc::new(Cell::new(0));
    let heard = reset.clone();
    library.on_reset_folder(move || heard.set(heard.get() + 1));
    ui.show().expect("shows");
    wait(50);
    click_named(&ui, "Reset to Default");
    assert_eq!(reset.get(), 0, "it is there already");
    library.set_in_default_folder(false);
    click_named(&ui, "Reset to Default");
    assert_eq!(reset.get(), 1);
}

#[test]
fn copying_can_be_stopped_once() {
    let ui = window(1200.0, 900.0);
    let dialog = ui.global::<ProgressDialog>();
    let stopped = Rc::new(Cell::new(0));
    let heard = stopped.clone();
    dialog.on_stopped(move || heard.set(heard.get() + 1));
    dialog.set_button("Cancel".into());
    dialog.set_open(true);
    ui.show().expect("shows");
    wait(50);
    click_named(&ui, "Cancel");
    assert_eq!(stopped.get(), 1);
    dialog.set_stopping(true);
    click_named(&ui, "Cancel");
    assert_eq!(stopped.get(), 1, "it is stopping already");
}

#[test]
fn a_backup_is_chosen_and_restored() {
    let ui = window(1200.0, 1100.0);
    ui.global::<Navigation>().set_current_tab(3);
    let backups = ui.global::<BackupSettings>();
    let dialog = ui.global::<RestoreDialog>();
    let shown = ui.as_weak();
    backups.on_restore(move || {
        let ui = shown.upgrade().expect("open");
        ui.global::<RestoreDialog>().set_open(true);
    });
    let answer = Rc::new(Cell::new(-9));
    let heard = answer.clone();
    dialog.on_answer(move |choice| heard.set(choice));
    ui.show().expect("shows");
    wait(50);
    click_named(&ui, "Restore Backup…");
    wait(50);
    let restore = "Restore and Reopen";
    let count = ElementHandle::find_by_accessible_label(&ui, restore).count();
    assert_eq!(count, 0, "there are no backups");
    click_named(&ui, "Cancel");
    assert_eq!(answer.get(), -1);

    let names = ["December 17", "December 16"].map(slint::SharedString::from);
    dialog.set_names(Rc::new(slint::VecModel::from(names.to_vec())).into());
    wait(50);
    let older = ElementHandle::find_by_element_type_name(&ui, "ChoiceRow")
        .nth(1)
        .expect("two rows");
    let corner = older.absolute_position();
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 20.0, corner.y + 10.0),
        10,
    );
    click_named(&ui, restore);
    assert_eq!(answer.get(), 1);
}
