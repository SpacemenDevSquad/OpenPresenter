//! The top bar, the panels and the window itself.

use super::support::{click_named, wait, window};
use crate::ui::{self, Sizes};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_top_bar_and_boxed_switches_change_what_is_shown() {
    // The smallest window: everything must still fit and be clickable.
    let ui = window(820.0, 520.0);
    ui.show().expect("shows");
    for (name, side) in [("Props", 1), ("Timers", 2)] {
        click_named(&ui, name);
        assert_eq!(ui.global::<ui::Navigation>().get_side_tab(), side, "{name}");
    }
    for (name, sidebar) in [("Playlist", 1), ("Reflow", 2), ("Library", 0)] {
        click_named(&ui, name);
        assert_eq!(
            ui.global::<ui::Navigation>().get_sidebar_tab(),
            sidebar,
            "{name}"
        );
    }
    for (name, screen) in [("Edit", 1), ("Overlays", 2), ("Macros", 4), ("Settings", 3)] {
        click_named(&ui, name);
        assert_eq!(
            ui.global::<ui::Navigation>().get_current_tab(),
            screen,
            "{name}"
        );
    }
    click_named(&ui, "Show");
    assert_eq!(ui.global::<ui::Navigation>().get_current_tab(), 0);
}

#[test]
fn the_window_buttons_keep_their_room_in_full_screen() {
    let ui = window(1400.0, 900.0);
    ui.set_window_buttons_width(80.0);
    ui.show().expect("shows");
    for full_screen in [false, true, false] {
        ui.global::<ui::AppActions>()
            .set_window_full_screen(full_screen);
        wait(50);
        let show = ElementHandle::find_by_element_type_name(&ui, "NavButton")
            .next()
            .expect("the Show button");
        // 8 to the bar's edge, then the room.
        assert_eq!(show.absolute_position().x, 88.0, "{full_screen}");
    }
}

#[test]
fn dragging_beside_a_sidebar_resizes_it_within_limits() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Library>().set_open(true);
    ui.show().expect("shows");
    let saved = Rc::new(RefCell::new(0));
    let count = saved.clone();
    let sizes = ui.global::<Sizes>();
    sizes.on_changed(move || *count.borrow_mut() += 1);
    let drag = |from: f32, to: f32| {
        let at = |x| LogicalPosition::new(x, 500.0);
        let button = PointerEventButton::Left;
        let step = (to - from) / 10.0;
        let mut events = vec![
            WindowEvent::PointerMoved { position: at(from) },
            WindowEvent::PointerPressed {
                position: at(from),
                button,
            },
        ];
        events.extend((1..=10).map(|n| WindowEvent::PointerMoved {
            position: at(from + step * n as f32),
        }));
        events.push(WindowEvent::PointerReleased {
            position: at(to),
            button,
        });
        for event in events {
            ui.window().dispatch_event(event);
            wait(10);
        }
    };
    // The gap after the left sidebar (8 + 300), and before the right one.
    drag(312.0, 362.0);
    assert_eq!(sizes.get_show_left(), 350.0);
    drag(1068.0, 1028.0);
    assert_eq!(sizes.get_show_right(), 360.0);
    assert_eq!(*saved.borrow(), 2);
    drag(362.0, 20.0);
    assert_eq!(sizes.get_show_left(), 270.0, "the narrowest");
    drag(282.0, 1000.0);
    assert_eq!(sizes.get_show_left(), 504.0, "36% of the window");
}

#[test]
fn windows_have_a_plain_color_under_the_haze() {
    // With a gradient as the window's own background, Slint's renderer
    // doesn't clear the mask that lines are drawn with, and icons and
    // outlines flash while the window is resized. That needs a real window
    // to see, so this only checks how the windows are written.
    for file in [
        include_str!("../../../ui/app.slint"),
        include_str!("../../../ui/playback/playback.slint"),
    ] {
        let (_, window) = file.split_once("inherits Window {").expect("a window");
        let (_, background) = window.split_once("    background: ").expect("a background");
        assert!(background.starts_with("Theme.window;"), "{background:.40}");
    }
}
