//! Keys still reach the show or the editor after clicking around: the parts
//! of the window are in separate files, and each must hand the keys back.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, AppWindow, ItemData, SlideData};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, VecModel};
use std::cell::Cell;
use std::rc::Rc;

/// Presses one key, which is the key of the command `id`.
fn press_command(ui: &AppWindow, id: &'static str) {
    ui.global::<ui::Commands>()
        .on_pressed(move |asked| asked == id);
    let text = slint::SharedString::from("x");
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

/// Clicks the + of the Edit tab, which gives the keys to the canvas.
fn click_add_slide(ui: &AppWindow) {
    // The + over the slide list: an icon, so it has no name to find it by.
    let lists = ElementHandle::find_by_element_type_name(ui, "SlideList");
    let list = lists.last().expect("the slide list");
    let right = list.absolute_position().x + list.size().width;
    let add = ElementHandle::find_by_element_type_name(ui, "IconButton")
        .find(|button| {
            let corner = button.absolute_position();
            corner.x < right && corner.y > list.absolute_position().y
        })
        .expect("the + button");
    let (corner, size) = (add.absolute_position(), add.size());
    let center = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), center, 10);
}

#[test]
fn the_show_keys_work_after_clicking_around() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Library>().set_open(true);
    let next = Rc::new(Cell::new(0));
    let count = next.clone();
    ui.global::<ui::Show>()
        .on_next(move || count.set(count.get() + 1));
    ui.show().expect("shows");
    for (clicks, names) in [
        (1, ["Edit", "Show"]),
        (2, ["Settings", "Show"]),
        (3, ["Show", "Props"]),
        (4, ["Show", "Timers"]),
    ] {
        for name in names {
            click_named(&ui, name);
        }
        press_command(&ui, "next-slide");
        assert_eq!(next.get(), clicks, "after {names:?}");
    }
    // Not while another screen or a dialog is open.
    ui.global::<ui::NameDialog>().set_open(true);
    press_command(&ui, "next-slide");
    ui.global::<ui::NameDialog>().set_open(false);
    click_named(&ui, "Settings");
    press_command(&ui, "next-slide");
    assert_eq!(next.get(), 4);
}

#[test]
fn the_editor_keys_work_after_adding_a_slide() {
    let ui = window(1400.0, 900.0);
    let item = ItemData {
        slides: Rc::new(VecModel::from(vec![SlideData::default()])).into(),
        ..Default::default()
    };
    ui.global::<ui::Show>()
        .set_items(Rc::new(VecModel::from(vec![item])).into());
    ui.global::<ui::Navigation>().set_current_tab(1);
    let undone = Rc::new(Cell::new(0));
    let count = undone.clone();
    ui.global::<ui::Editor>()
        .on_undo(move || count.set(count.get() + 1));
    let added = Rc::new(Cell::new(0));
    let count = added.clone();
    ui.global::<ui::Editor>()
        .on_slide_action(move |_, _| count.set(count.get() + 1));
    ui.show().expect("shows");
    click_add_slide(&ui);
    assert_eq!(added.get(), 1, "the + was clicked");
    press_command(&ui, "undo");
    assert_eq!(undone.get(), 1);
}

#[test]
fn escape_leaves_full_screen_when_nothing_else_needs_it() {
    let ui = window(1400.0, 900.0);
    let left = Rc::new(Cell::new(0));
    let count = left.clone();
    let app_actions = ui.global::<ui::AppActions>();
    app_actions.on_window_command(move |command| {
        assert_eq!(command, 2, "full screen on or off");
        count.set(count.get() + 1);
    });
    ui.show().expect("shows");
    let escape = || {
        let text: slint::SharedString = Key::Escape.into();
        for event in [
            WindowEvent::KeyPressed { text: text.clone() },
            WindowEvent::KeyReleased { text },
        ] {
            ui.window().dispatch_event(event);
        }
        wait(20);
        left.replace(0)
    };
    assert_eq!(escape(), 0, "not in full screen");
    app_actions.set_window_full_screen(true);
    for name in ["Edit", "Overlays", "Macros", "Settings", "Show"] {
        click_named(&ui, name);
        wait(20);
        assert_eq!(escape(), 1, "on {name}");
    }
    let dialog = ui.global::<ui::NameDialog>();
    dialog.set_open(true);
    wait(20);
    assert_eq!(escape(), 0, "a dialog is open");
    dialog.set_open(false);
    wait(20);
    assert_eq!(escape(), 1, "after the dialog");

    // In the editor it lets go of the selected element first.
    click_named(&ui, "Edit");
    click_add_slide(&ui);
    let editor = ui.global::<ui::Editor>();
    editor.set_selected_count(1);
    assert_eq!(escape(), 0, "an element is selected");
    editor.set_selected_count(0);
    assert_eq!(escape(), 1, "nothing is selected");
}
