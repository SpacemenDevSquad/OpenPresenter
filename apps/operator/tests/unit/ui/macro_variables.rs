//! The Macros tab's variables (ADR-0014): the set block's kind menu, and
//! its name oval, which renames on a click and gives a copy on a drag.

use super::support::{click_at, wait, window};
use crate::ui::{self, MacroBlock, Macros};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn press(ui: &ui::AppWindow, text: SharedString) {
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

#[test]
fn the_palettes_kind_menu_shows_that_kinds_set_block() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_palette_open(true);
    ui.show().expect("shows");
    wait(50);
    let oval = ElementHandle::find_by_element_type_name(&ui, "NameOval")
        .next()
        .expect("the palette's set block");
    let corner = oval.absolute_position();
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 10.0, corner.y + oval.size().height / 2.0),
        20,
    );
    for key in [Key::DownArrow, Key::DownArrow, Key::Return] {
        press(&ui, key.into());
    }
    assert_eq!(macros.get_palette_set_kind(), 43, "Number, the second kind");
}

/// One "set" block for a number variable named "count", on the canvas.
fn set_block() -> MacroBlock {
    MacroBlock {
        kind: 43,
        x: 0.0,
        y: 0.0,
        shown: true,
        value: "count".into(),
        value2: "0".into(),
        value_kind: -1,
        value2_kind: -1,
        condition_left_kind: -1,
        condition_right_kind: -1,
        condition_timer: -1,
        ..MacroBlock::default()
    }
}

/// The canvas with one set block; returns the window and where its name
/// oval's middle is.
fn canvas_with_a_set_block() -> (ui::AppWindow, LogicalPosition) {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_palette_open(false);
    macros.set_has_macro(true);
    macros.set_blocks(Rc::new(VecModel::from(vec![set_block()])).into());
    ui.show().expect("shows");
    wait(50);
    let label = ElementHandle::find_by_element_type_name(&ui, "NameOval")
        .next()
        .expect("the set block's name");
    let (corner, size) = (label.absolute_position(), label.size());
    // The name is the right end of the oval pair.
    let middle = LogicalPosition::new(corner.x + size.width - 20.0, corner.y + size.height / 2.0);
    (ui, middle)
}

#[test]
fn clicking_the_name_renames_the_variable() {
    let (ui, middle) = canvas_with_a_set_block();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    ui.global::<Macros>()
        .on_set_value(move |id, slot, text| note.borrow_mut().push((id, slot, text.to_string())));
    click_at(ui.window(), middle, 20);
    for letter in ["t", "o", "t", "a", "l"] {
        press(&ui, letter.into());
    }
    press(&ui, Key::Return.into());
    assert_eq!(heard.borrow().as_slice(), [(0, 0, "total".to_string())]);
}

#[test]
fn dragging_the_name_takes_a_copy_out() {
    let (ui, middle) = canvas_with_a_set_block();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    ui.global::<Macros>()
        .on_detach(move |id, place, _, _| note.borrow_mut().push((id, place)));
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: middle,
        button: PointerEventButton::Left,
    });
    for step in 1..=5 {
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(middle.x + 10.0 * step as f32, middle.y + 10.0),
        });
        wait(10);
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(middle.x + 60.0, middle.y + 10.0),
        button: PointerEventButton::Left,
    });
    wait(20);
    assert_eq!(heard.borrow().as_slice(), [(0, 0)]);
}
