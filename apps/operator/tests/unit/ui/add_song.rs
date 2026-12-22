//! The Library tab's +: its menu, Import and Paste Lyrics.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{AddSong, AppWindow, Commands, Files, Library, Navigation, Show};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

/// The window with its Library tab open, and what it asked for.
fn library() -> (AppWindow, Rc<RefCell<Vec<String>>>) {
    let ui = window(1400.0, 900.0);
    ui.global::<Navigation>().set_sidebar_tab(0);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = |text: &'static str| {
        let heard = heard.clone();
        move || heard.borrow_mut().push(text.to_string())
    };
    ui.global::<Library>().on_new_deck(note("blank"));
    let files = ui.global::<Files>();
    files.on_import_text(note("text"));
    files.on_import_deck(note("deck"));
    files.on_import_propresenter_folder(note("folder"));
    files.on_import_propresenter_songs(note("songs"));
    files.on_import_powerpoint(note("powerpoint"));
    files.on_import_bible_verses(note("verses"));
    ui.global::<AddSong>().on_paste(note("paste"));
    ui.global::<Show>().on_next(note("next slide"));
    ui.global::<Commands>()
        .on_pressed(|asked| asked == "next-slide");
    ui.show().expect("shows");
    wait(50);
    (ui, heard)
}

fn press(ui: &AppWindow, key: impl Into<SharedString>) {
    let text = key.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

fn click(ui: &AppWindow, element: &ElementHandle) {
    let (corner, size) = (element.absolute_position(), element.size());
    let middle = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), middle, 20);
}

/// Clicks + and chooses the menu's item at `place`, from 1.
fn choose(ui: &AppWindow, place: usize) {
    let add = ElementHandle::find_by_element_id(ui, "LibraryTab::add-menu")
        .next()
        .expect("the + button");
    click(ui, &add);
    for _ in 0..place {
        press(ui, Key::DownArrow);
    }
    press(ui, Key::Return);
    wait(50);
}

fn rows(ui: &AppWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(ui, "ChoiceRow").collect()
}

#[test]
fn blank_makes_a_deck_at_once() {
    let (ui, heard) = library();
    choose(&ui, 3);
    press(&ui, Key::PageDown);
    assert_eq!(heard.take(), ["blank", "next slide"]);
}

#[test]
fn import_offers_what_the_file_menu_does() {
    let (ui, heard) = library();
    for place in 0..6 {
        choose(&ui, 1);
        assert_eq!(rows(&ui).len(), 6);
        click(&ui, &rows(&ui)[place]);
        wait(50);
        assert!(rows(&ui).is_empty(), "it closes first");
    }
    let asked = ["text", "deck", "folder", "songs", "powerpoint", "verses"];
    assert_eq!(heard.take(), asked);
    choose(&ui, 1);
    click_named(&ui, "Cancel");
    wait(50);
    assert!(rows(&ui).is_empty() && heard.take().is_empty());
}

#[test]
fn lyrics_are_typed_then_added() {
    let (ui, heard) = library();
    let song = ui.global::<AddSong>();
    choose(&ui, 2);
    click_named(&ui, "Add");
    assert!(heard.take().is_empty(), "there is nothing to add");
    // The box has the keys at once, and Enter starts a line.
    for key in ["O", "n", "e"] {
        press(&ui, key);
    }
    press(&ui, Key::Return);
    press(&ui, "2");
    assert_eq!(song.get_lyrics(), "One\n2");
    click_at(ui.window(), LogicalPosition::new(700.0, 880.0), 20);
    assert!(song.get_paste_open(), "a click beside it keeps it open");
    click_named(&ui, "Add");
    assert_eq!(heard.take(), ["paste"]);
    assert!(!song.get_paste_open());
    assert_eq!(song.get_lyrics(), "One\n2", "kept until it is added");

    choose(&ui, 2);
    click_named(&ui, "Cancel");
    assert_eq!(song.get_lyrics(), "");
}

#[test]
fn long_lyrics_scroll_with_the_cursor() {
    let (ui, _) = library();
    choose(&ui, 2);
    let input = || {
        ElementHandle::find_by_element_id(&ui, "TextBox::input")
            .next()
            .expect("the box")
    };
    let top = input().absolute_position().y;
    for _ in 0..60 {
        press(&ui, Key::Return);
    }
    press(&ui, "x");
    let moved = input();
    assert!(moved.absolute_position().y < top - 300.0, "it scrolled");
    let end = moved.absolute_position().y + moved.size().height;
    let field = ElementHandle::find_by_element_type_name(&ui, "TextBox")
        .next()
        .expect("the box");
    let bottom = field.absolute_position().y + field.size().height;
    assert!(end <= bottom, "the last line is in the box: {end}");
}
