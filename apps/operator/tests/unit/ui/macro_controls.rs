//! The Macros tab's controls: the palette's categories, Run beside the zoom
//! buttons, and the macro list's width.

use super::support::{click_at, wait, window};
use crate::ui::{self, Macros, Sizes};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn class_blocks_are_slide_blocks_and_join_is_logic() {
    let ui = window(1400.0, 900.0);
    let macros = ui.global::<Macros>();
    // "forward" stands for Slides, "repeat" for Logic.
    for class_block in [20, 21, 22] {
        assert_eq!(macros.invoke_color(class_block), macros.invoke_color(1));
    }
    assert_eq!(macros.invoke_color(41), macros.invoke_color(7));
    let palette = include_str!("../../../ui/macros/palette.slint");
    assert!(palette.contains("[23, 1, 2, 17, 18, 20, 21, 22]"), "Slides");
    assert!(palette.contains("[25, 19]"), "Screens");
    assert!(
        palette.contains("[38, 34, 35, 36, 37, 33, 39, 40]"),
        "Timers"
    );
    assert!(palette.contains("[7, 8, 28, 29, 26, 27, 41]"), "Logic");
}

#[test]
fn run_runs_the_macro_in_the_list() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    let runs = Rc::new(RefCell::new(0));
    let count = runs.clone();
    macros.on_run_selected(move || *count.borrow_mut() += 1);
    ui.show().expect("shows");
    wait(50);
    // The last of the round buttons over the canvas.
    let run = ElementHandle::find_by_element_type_name(&ui, "ZoomButton")
        .last()
        .expect("the Run button");
    let (corner, size) = (run.absolute_position(), run.size());
    let middle = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    assert!(corner.y + size.height > 850.0, "at the bottom");
    click_at(ui.window(), middle, 20);
    assert_eq!(*runs.borrow(), 1);
}

#[test]
fn dragging_beside_the_macro_list_resizes_it() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let sizes = ui.global::<Sizes>();
    let saved = Rc::new(RefCell::new(0));
    let count = saved.clone();
    sizes.on_changed(move || *count.borrow_mut() += 1);
    ui.show().expect("shows");
    wait(50);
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
    // The gap after the list (8 + 220).
    drag(232.0, 282.0);
    assert_eq!(sizes.get_macros_left(), 270.0);
    assert_eq!(*saved.borrow(), 1);
    drag(282.0, 20.0);
    assert_eq!(sizes.get_macros_left(), 180.0, "the narrowest");
}

#[test]
fn the_arrows_hide_the_sidebars_and_stay_at_the_canvas_corners() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    ui.show().expect("shows");
    wait(50);
    let arrow = |left: bool| {
        let buttons: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "ZoomButton")
            .filter(|button| button.absolute_position().y < 200.0)
            .collect();
        assert_eq!(buttons.len(), 2, "one arrow per sidebar");
        let button = if left { &buttons[0] } else { &buttons[1] };
        let (corner, size) = (button.absolute_position(), button.size());
        (
            corner.x,
            LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0),
        )
    };
    let lists = || ElementHandle::find_by_element_type_name(&ui, "MacroList").count();
    // Beside the list (8 + 220, and 16 in).
    let (x, middle) = arrow(true);
    assert_eq!(x, 244.0);
    click_at(ui.window(), middle, 20);
    assert!(!macros.get_list_open());
    assert_eq!(lists(), 0);
    assert_eq!(arrow(true).0, 16.0, "only the arrow is left");
    // Beside the palette (400 + 8, then 16 and the button in).
    let (x, middle) = arrow(false);
    assert_eq!(x, 1400.0 - 408.0 - 16.0 - 36.0);
    click_at(ui.window(), middle, 20);
    assert!(!macros.get_palette_open());
    assert_eq!(
        arrow(false).0,
        1400.0 - 16.0 - 36.0,
        "only the arrow is left"
    );
    click_at(ui.window(), arrow(true).1, 20);
    assert!(macros.get_list_open());
    assert_eq!(lists(), 1);
}
