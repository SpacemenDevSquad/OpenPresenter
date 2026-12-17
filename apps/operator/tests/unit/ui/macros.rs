//! The Macros tab: the menus of the blocks' values.

use super::support::{click_at, wait, window};
use crate::ui::{self, MacroBlock, Macros};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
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
