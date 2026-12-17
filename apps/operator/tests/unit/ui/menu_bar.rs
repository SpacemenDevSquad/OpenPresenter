//! The menu bar where Slint draws it, as on Linux (macOS has its own).

use super::support::{click_at, wait, window};
use crate::ui::{self, Files};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_show_has_its_keys_back_after_a_menu_in_the_file_menu() {
    let ui = window(1400.0, 900.0);
    let files = ui.global::<Files>();
    let recent: Vec<SharedString> = vec!["Sunday.opp".into()];
    ui.global::<ui::Navigation>().set_system_menus(false);
    files.set_recent(Rc::new(VecModel::from(recent)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    files.on_new(move || note.borrow_mut().push("new".to_string()));
    let note = heard.clone();
    files.on_open_recent(move |index| note.borrow_mut().push(format!("recent {index}")));
    let note = heard.clone();
    ui.global::<ui::Show>()
        .on_next(move || note.borrow_mut().push("next slide".into()));
    ui.global::<ui::Commands>()
        .on_pressed(|asked| asked == "next-slide");
    ui.show().expect("shows");
    wait(50);
    let press = |text: SharedString| {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        wait(20);
    };
    let open_file_menu = || click_at(ui.window(), LogicalPosition::new(20.0, 12.0), 20);

    open_file_menu();
    press(Key::DownArrow.into());
    press(Key::Return.into());
    wait(50);
    press("x".into());
    assert_eq!(heard.take(), ["new", "next slide"], "a plain item");

    open_file_menu();
    for _ in 0..3 {
        press(Key::DownArrow.into());
    }
    press(Key::RightArrow.into());
    press(Key::DownArrow.into());
    press(Key::Return.into());
    wait(50);
    press("x".into());
    assert_eq!(heard.take(), ["recent 0", "next slide"], "a menu in it");

    // So do the editor and the Macros tab.
    let note = heard.clone();
    ui.global::<ui::Editor>()
        .on_undo(move || note.borrow_mut().push("editor undo".into()));
    let note = heard.clone();
    ui.global::<ui::Macros>()
        .on_undo(move || note.borrow_mut().push("macro undo".into()));
    ui.global::<ui::Commands>()
        .on_pressed(|asked| asked == "undo");
    for (tab, undone) in [(1, "editor undo"), (4, "macro undo")] {
        ui.global::<ui::Navigation>().set_current_tab(tab);
        wait(50);
        open_file_menu();
        for _ in 0..3 {
            press(Key::DownArrow.into());
        }
        press(Key::RightArrow.into());
        press(Key::DownArrow.into());
        press(Key::Return.into());
        wait(50);
        press("x".into());
        assert_eq!(heard.take(), ["recent 0", undone], "tab {tab}");
    }
}
