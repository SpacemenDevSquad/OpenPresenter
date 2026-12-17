//! Drop-downs, text fields and checkboxes.

use super::support::{click_at, window};
use crate::ui::{self};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, LogicalSize, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_drop_down_opens_and_chooses() {
    let ui = window(1400.0, 900.0);
    let library = ui.global::<ui::Library>();
    library.set_open(true);
    ui.global::<ui::Navigation>().set_sidebar_tab(0);
    library.set_filters(Rc::new(VecModel::from(vec!["All".into(), "Hymns".into()])).into());
    ui.show().expect("shows");
    let find = || {
        i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "DropDown")
            .next()
            .expect("the category filter")
    };
    let (corner, size) = (find().absolute_position(), find().size());
    let click = |y: f32| {
        let position = LogicalPosition::new(corner.x + 40.0, corner.y + y);
        click_at(ui.window(), position, 30);
    };
    click(size.height / 2.0);
    // The second row of the list under it.
    click(size.height + 4.0 + 6.0 + 28.0 + 14.0);
    assert_eq!(library.get_filter_index(), 1);
}

#[test]
fn a_text_field_takes_typing_and_a_checkbox_ticks() {
    let ui = window(1400.0, 900.0);
    let library = ui.global::<ui::Library>();
    library.set_open(true);
    ui.global::<ui::Navigation>().set_sidebar_tab(0);
    let searched = Rc::new(RefCell::new(String::new()));
    let heard = searched.clone();
    library.on_searched(move |text| *heard.borrow_mut() = text.into());
    ui.show().expect("shows");
    let click = |window: &slint::Window, element: i_slint_backend_testing::ElementHandle| {
        let (corner, size) = (element.absolute_position(), element.size());
        let position = LogicalPosition::new(corner.x + 10.0, corner.y + size.height / 2.0);
        click_at(window, position, 0);
    };
    let field = i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "TextField")
        .next()
        .expect("the search field");
    click(ui.window(), field);
    for text in ["g", "o"] {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    }
    assert_eq!(*searched.borrow(), "go");

    let playback = crate::ui::PlaybackWindow::new().expect("the window loads");
    playback.window().set_size(LogicalSize::new(900.0, 700.0));
    let looping = Rc::new(RefCell::new(Vec::new()));
    let heard = looping.clone();
    playback.on_set_looping(move |on| heard.borrow_mut().push(on));
    playback.show().expect("shows");
    let tick = || {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&playback, "Loop")
            .next()
            .expect("the checkbox")
    };
    click(playback.window(), tick());
    playback
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    assert_eq!(*looping.borrow(), [true, false]);
}
