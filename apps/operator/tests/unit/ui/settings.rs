//! The Settings tab.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self};
use i_slint_backend_testing::ElementHandle;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn the_settings_sidebar_scrolls_in_a_low_window() {
    let ui = window(820.0, 520.0);
    let navigation = ui.global::<ui::Navigation>();
    navigation.set_current_tab(3);
    ui.show().expect("shows");
    let last = || {
        let entry = ElementHandle::find_by_element_type_name(&ui, "SidebarEntry")
            .last()
            .expect("an entry");
        (entry.absolute_position(), entry.size())
    };
    let position = LogicalPosition::new(100.0, 400.0);
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -500.0,
    });
    wait(500);
    let (corner, size) = last();
    assert!(corner.y + size.height < 520.0, "Credits is in view");
    let position = LogicalPosition::new(corner.x + 20.0, corner.y + size.height / 2.0);
    click_at(ui.window(), position, 200);
    assert_eq!(navigation.get_settings_page(), 3);
}

/// The corner and size of every element of this type.
fn boxes(ui: &ui::AppWindow, element_type: &str) -> Vec<(LogicalPosition, LogicalSize)> {
    ElementHandle::find_by_element_type_name(ui, element_type)
        .map(|element| (element.absolute_position(), element.size()))
        .collect()
}

#[test]
fn the_library_buttons_wrap_in_a_small_window_rather_than_squeeze() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    ui.show().expect("shows");
    for (window_width, one_row) in [(1400.0, true), (820.0, false)] {
        ui.window().set_size(LogicalSize::new(window_width, 900.0));
        wait(50);
        for (element_type, count, width) in
            [("LibraryButton", 5, 150.0), ("BackupButton", 4, 180.0)]
        {
            let buttons = boxes(&ui, element_type);
            assert_eq!(buttons.len(), count);
            let first_y = buttons[0].0.y;
            for (corner, size) in &buttons {
                assert_eq!(size.width, width, "{element_type} at {window_width}");
                assert!(corner.x + size.width < window_width, "in the window");
            }
            let rows = buttons
                .iter()
                .filter(|(corner, _)| corner.y != first_y)
                .count();
            assert_eq!(rows == 0, one_row, "{element_type} at {window_width}");
        }
    }
}

#[test]
fn no_categories_yet_is_in_the_middle_of_its_box() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    ui.show().expect("shows");
    wait(50);
    let text = ElementHandle::find_by_accessible_label(&ui, "No categories yet.")
        .next()
        .expect("the placeholder");
    let (corner, size) = (text.absolute_position(), text.size());
    // The box is 240 high and as wide as the page.
    assert_eq!(size.height, 240.0);
    assert!(size.width > 600.0, "{}", size.width);
    assert!(corner.x < 300.0 + 30.0, "{}", corner.x);
}

#[test]
fn the_backup_fields_are_the_same_width() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    ui.show().expect("shows");
    let row = |label: &str| {
        let text = ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .expect("the label");
        let y = text.absolute_position().y;
        move |found: &(LogicalPosition, LogicalSize)| (found.0.y - y).abs() < 20.0
    };
    let schedule = boxes(&ui, "DropDown").into_iter().find(row("Back up"));
    let arrows = boxes(&ui, "StepArrows")
        .into_iter()
        .find(row("Keep the last"));
    let (schedule, arrows) = (schedule.expect("a drop-down"), arrows.expect("arrows"));
    let right_edge = |(corner, size): (LogicalPosition, LogicalSize)| corner.x + size.width;
    assert!((right_edge(schedule) - right_edge(arrows)).abs() < 0.5);
}

#[test]
fn back_up_now_is_off_while_a_backup_is_made() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let backups = ui.global::<ui::BackupSettings>();
    let asked = Rc::new(Cell::new(0));
    let heard = asked.clone();
    backups.on_back_up_now(move || heard.set(heard.get() + 1));
    ui.show().expect("shows");
    click_named(&ui, "Back Up Now");
    assert_eq!(asked.get(), 1);
    backups.set_running(true);
    click_named(&ui, "Back Up Now");
    assert_eq!(asked.get(), 1);
}

#[test]
fn deck_defaults_show_time_and_direction_only_when_they_apply() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    ui.show().expect("shows");
    // Each row shown makes the Deck section taller.
    let height = || {
        ElementHandle::find_by_element_type_name(&ui, "DeckOptions")
            .next()
            .expect("the Deck section")
            .size()
            .height
    };
    let deck = ui.global::<ui::DeckSettings>();
    let start = height();
    // None: neither.
    deck.set_transition(0);
    wait(50);
    let none = height();
    assert_eq!(start, none, "None is where it starts");
    // Fade: a time, no direction.
    deck.set_transition(1);
    wait(50);
    let fade = height();
    assert!(fade > none + 20.0, "{fade} after {none}");
    // Push: a direction too.
    deck.set_transition(5);
    wait(50);
    let push = height();
    assert!(push > fade + 20.0, "{push} after {fade}");
    assert!((push - fade - (fade - none)).abs() < 0.5, "one row each");
    // Confetti: a time, no direction.
    deck.set_transition(6);
    wait(50);
    assert_eq!(height(), fade, "Confetti has no direction");
}
