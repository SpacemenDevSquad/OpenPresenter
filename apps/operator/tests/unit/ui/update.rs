//! The update pop-up while an update downloads and installs.

use super::support::{click_named, wait, window};
use crate::ui::{AppWindow, UpdateDialog};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;
use std::cell::Cell;
use std::rc::Rc;

/// How wide the bar is, and how much of it is filled.
fn bar(ui: &AppWindow) -> Option<(f32, f32)> {
    let bar = ElementHandle::find_by_element_type_name(ui, "ProgressBar").next()?;
    let fill = ElementHandle::find_by_element_id(ui, "ProgressBar::fill").next()?;
    Some((bar.size().width, fill.size().width))
}

/// The names of the pop-up's buttons.
fn buttons(ui: &AppWindow) -> Vec<String> {
    ["Update Now", "Release Notes", "Ignore", "Cancel", "OK"]
        .into_iter()
        .filter(|name| {
            ElementHandle::find_by_accessible_label(ui, name)
                .any(|element| element.accessible_role() == Some(AccessibleRole::Button))
        })
        .map(String::from)
        .collect()
}

#[test]
fn a_bar_fills_while_downloading_and_only_then_can_it_be_canceled() {
    let ui = window(1400.0, 900.0);
    let dialog = ui.global::<UpdateDialog>();
    dialog.set_open(true);
    dialog.set_can_install(true);
    dialog.set_has_notes(true);
    let answered = Rc::new(Cell::new(-1));
    let heard = answered.clone();
    dialog.on_answer(move |answer| heard.set(answer));
    ui.show().expect("shows");
    wait(50);
    assert_eq!(buttons(&ui), ["Update Now", "Release Notes", "Ignore"]);
    assert_eq!(bar(&ui), None, "no bar before it starts");

    dialog.set_mode(1);
    dialog.set_has_notes(false);
    wait(50);
    assert_eq!(buttons(&ui), ["Cancel"]);
    assert_eq!(bar(&ui).expect("a bar").1, 0.0);
    dialog.set_progress(0.5);
    // Reading it starts the movement.
    bar(&ui);
    wait(300);
    let (whole, filled) = bar(&ui).expect("a bar");
    assert!((filled - whole / 2.0).abs() < 1.0, "{filled} of {whole}");
    click_named(&ui, "Cancel");
    assert_eq!(answered.get(), 3);

    dialog.set_mode(4);
    wait(50);
    assert!(buttons(&ui).is_empty(), "installing can't be canceled");
    let shows = ElementHandle::find_by_element_type_name(&ui, "ProgressBar").count();
    assert_eq!(shows, 1);

    dialog.set_mode(3);
    wait(50);
    assert_eq!(buttons(&ui), ["OK"]);
}
