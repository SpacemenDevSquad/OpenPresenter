//! The Macros tab: the menus of the blocks' values.

use super::support::{click_at, wait, window};
use crate::ui::{self, MacroBlock, Macros};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_canvas_keeps_its_keys_after_choosing_from_a_blocks_menu() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_has_macro(true);
    // "black screen on display …".
    let block = MacroBlock {
        kind: 3,
        shown: true,
        value_kind: -1,
        value2_kind: -1,
        condition_timer: -1,
        ..Default::default()
    };
    macros.set_blocks(Rc::new(VecModel::from(vec![block])).into());
    let displays: Vec<SharedString> = vec!["Left".into(), "Right".into()];
    macros.set_display_names(Rc::new(VecModel::from(displays)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    macros.on_choose(move |_, slot, index| {
        note.borrow_mut().push(format!("display {index} in {slot}"));
    });
    let note = heard.clone();
    macros.on_undo(move || note.borrow_mut().push("undo".into()));
    ui.show().expect("shows");
    macros.set_pan_x(400.0);
    macros.set_pan_y(300.0);
    wait(50);
    let press = |text: SharedString| {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        wait(20);
    };
    // The canvas has the keys once it was clicked.
    click_at(ui.window(), LogicalPosition::new(700.0, 700.0), 20);
    let slot = ElementHandle::find_by_element_type_name(&ui, "ValueSlot")
        .find(|slot| {
            let corner = slot.absolute_position();
            corner.x > 400.0 && corner.x < 1000.0 && corner.y > 300.0
        })
        .expect("the block's display");
    let (corner, size) = (slot.absolute_position(), slot.size());
    let middle = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    for _ in 0..2 {
        click_at(ui.window(), middle, 20);
        press(Key::DownArrow.into());
        press(Key::DownArrow.into());
        press(Key::Return.into());
    }
    ui.global::<ui::Commands>()
        .on_pressed(|asked| asked == "undo");
    press("z".into());
    assert_eq!(heard.take(), ["display 1 in 0", "display 1 in 0", "undo"]);
}

#[test]
fn every_palette_block_fits_inside_the_palette() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    ui.global::<Macros>().set_palette_open(true);
    ui.show().expect("shows");
    wait(50);
    let palette = ElementHandle::find_by_element_type_name(&ui, "BlockPalette")
        .next()
        .expect("the palette");
    let right_edge = palette.absolute_position().x + palette.size().width;
    let widest = ElementHandle::find_by_element_type_name(&ui, "PaletteBlock")
        .map(|block| block.absolute_position().x + block.size().width)
        .fold(0.0_f32, f32::max);
    assert!(
        widest <= right_edge,
        "a block ends at {widest}, the palette at {right_edge}"
    );
}

/// A trackpad's first wheel event of a swipe is passed on by the list
/// (Slint ignores it there); the testing backend can't send those phases,
/// so this sends what it can.
#[test]
fn scrolling_the_palette_neither_pans_the_canvas_nor_scrolls_sideways() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_palette_open(true);
    ui.show().expect("shows");
    macros.set_pan_x(400.0);
    macros.set_pan_y(300.0);
    wait(50);
    let first_block_x = || {
        ElementHandle::find_by_element_type_name(&ui, "PaletteBlock")
            .next()
            .expect("a block")
            .absolute_position()
            .x
    };
    let before = first_block_x();
    let palette = ElementHandle::find_by_element_type_name(&ui, "BlockPalette")
        .next()
        .expect("the palette");
    let position = LogicalPosition::new(
        palette.absolute_position().x + palette.size().width - 60.0,
        palette.absolute_position().y + 300.0,
    );
    // Up past the top, sideways as a trackpad does, and down past the end.
    for (delta_x, delta_y) in [
        (0.0, 200.0),
        (-120.0, 0.0),
        (-40.0, -30.0),
        (0.0, -5000.0),
        (0.0, -200.0),
        (-10.0, -200.0),
    ] {
        ui.window().dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x,
            delta_y,
        });
        wait(50);
    }
    assert_eq!((macros.get_pan_x(), macros.get_pan_y()), (400.0, 300.0));
    assert_eq!(first_block_x(), before, "no sideways scrolling");
}

/// A selected Repeat with a block inside: its outline is drawn again in a
/// layer over every block, so the block inside doesn't hide it.
#[test]
fn a_selected_blocks_outline_is_drawn_over_the_blocks_inside() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_has_macro(true);
    let plain = MacroBlock {
        shown: true,
        value_kind: -1,
        value2_kind: -1,
        condition_timer: -1,
        ..Default::default()
    };
    let repeat = MacroBlock {
        kind: 8,
        selected: true,
        body_height: 48.0,
        ..plain.clone()
    };
    let inside = MacroBlock {
        kind: 3,
        x: 16.0,
        y: 48.0,
        depth: 1,
        ..plain
    };
    let blocks = Rc::new(VecModel::from(vec![repeat.clone(), inside]));
    macros.set_blocks(blocks.clone().into());
    ui.show().expect("shows");
    wait(50);
    let shapes_like_the_repeat = || {
        let shapes: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "BlockShape")
            .map(|shape| shape.size())
            .collect();
        let biggest = shapes.iter().map(|size| size.height).fold(0.0, f32::max);
        shapes.iter().filter(|size| size.height == biggest).count()
    };
    assert_eq!(shapes_like_the_repeat(), 2, "the block and its outline");
    blocks.set_row_data(
        0,
        MacroBlock {
            selected: false,
            ..repeat
        },
    );
    wait(50);
    assert_eq!(shapes_like_the_repeat(), 1, "no outline when not selected");
}

/// A palette block's menu chooses there, for the blocks dragged out of it.
#[test]
fn a_palette_blocks_menu_chooses_in_the_palette() {
    let ui = window(1400.0, 1600.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_palette_open(true);
    let displays: Vec<SharedString> = vec!["Left".into(), "Right".into()];
    macros.set_display_names(Rc::new(VecModel::from(displays)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    macros.on_choose_in_palette(move |kind, slot, index| {
        note.borrow_mut().push((kind, slot, index));
    });
    let note = heard.clone();
    macros.on_choose(move |_, _, _| note.borrow_mut().push((-1, -1, -1)));
    ui.show().expect("shows");
    wait(50);
    let palette_x = ElementHandle::find_by_element_type_name(&ui, "BlockPalette")
        .next()
        .expect("the palette")
        .absolute_position()
        .x;
    // The first menu in the palette: a display's (Events has none).
    let slots: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "ValueSlot")
        .filter(|slot| slot.absolute_position().x > palette_x)
        .collect();
    for slot in slots {
        let (corner, size) = (slot.absolute_position(), slot.size());
        let middle =
            LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
        click_at(ui.window(), middle, 20);
        for key in [Key::DownArrow, Key::DownArrow, Key::Return] {
            let text: SharedString = key.into();
            ui.window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
            wait(20);
        }
        if !heard.borrow().is_empty() {
            break;
        }
    }
    let heard = heard.borrow();
    let &[(kind, slot, index)] = heard.as_slice() else {
        panic!("one choice in the palette, heard {heard:?}");
    };
    assert!(kind >= 0, "chosen in the palette, not on the canvas");
    assert_eq!((slot, index), (0, 1), "the second display, kind {kind}");
}

/// Palette blocks are drawn over the area that drags them: a press on a
/// block's words still drags a new block out.
#[test]
fn a_palette_block_still_drags_out() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(4);
    let macros = ui.global::<Macros>();
    macros.set_palette_open(true);
    macros.set_has_macro(true);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    macros.on_start_new(move |kind, _, _| note.borrow_mut().push(kind));
    ui.show().expect("shows");
    wait(50);
    let block = ElementHandle::find_by_element_type_name(&ui, "PaletteBlock")
        .next()
        .expect("a palette block");
    let corner = block.absolute_position();
    let start = LogicalPosition::new(corner.x + 12.0, corner.y + block.size().height / 2.0);
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button: slint::platform::PointerEventButton::Left,
    });
    for step in 1..=5 {
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(start.x - 40.0 * step as f32, start.y),
        });
        wait(10);
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(start.x - 200.0, start.y),
        button: slint::platform::PointerEventButton::Left,
    });
    wait(20);
    assert_eq!(heard.borrow().len(), 1, "one block dragged out");
}
