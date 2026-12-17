//! Settings → Library, and the pop-up while the library is copied.

use super::support::{click_named, wait, window};
use crate::ui::{Library, Navigation, ProgressDialog};
use slint::ComponentHandle;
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
