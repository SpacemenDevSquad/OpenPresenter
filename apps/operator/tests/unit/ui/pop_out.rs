//! Show tab: the pop-out button over the output preview.

use super::support::{click_at, wait, window};
use crate::ui::{self, AppWindow};
use i_slint_backend_testing::ElementHandle;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::Cell;
use std::rc::Rc;

/// The Show tab, with a count of the pop-outs asked for.
fn show_tab(can_pop_out: bool) -> (AppWindow, Rc<Cell<u32>>) {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Library>().set_open(true);
    let output_preview = ui.global::<ui::OutputPreview>();
    output_preview.set_can_pop_out(can_pop_out);
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    output_preview.on_pop_out(move || count.set(count.get() + 1));
    ui.show().expect("shows");
    wait(50);
    (ui, asked)
}

/// Rests the pointer near the top-left of the output preview, just under
/// the row with the display's name.
fn point_at_preview(ui: &AppWindow) {
    let arrow = ElementHandle::find_by_element_type_name(ui, "ChevronButton")
        .next()
        .expect("the display arrows");
    let (corner, size) = (arrow.absolute_position(), arrow.size());
    let position = LogicalPosition::new(corner.x + 40.0, corner.y + size.height + 40.0);
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    wait(20);
}

/// The pop-out buttons that can be seen.
fn shown_buttons(ui: &AppWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(ui, "PopOutButton").collect()
}

#[test]
fn pointing_at_the_preview_shows_the_pop_out_button() {
    let (ui, asked) = show_tab(true);
    assert!(shown_buttons(&ui).is_empty(), "hidden until pointed at");
    point_at_preview(&ui);
    let buttons = shown_buttons(&ui);
    assert_eq!(buttons.len(), 1);
    let (corner, size) = (buttons[0].absolute_position(), buttons[0].size());
    let middle = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), middle, 20);
    assert_eq!(asked.get(), 1);
}

#[test]
fn without_a_display_there_is_no_pop_out_button() {
    let (ui, _) = show_tab(false);
    point_at_preview(&ui);
    assert!(shown_buttons(&ui).is_empty());
}

#[test]
fn the_pop_out_button_fades_out_instead_of_vanishing() {
    let (ui, _) = show_tab(true);
    point_at_preview(&ui);
    // Nothing is drawn in tests, so a fade starts only once something
    // looks at the button, as each drawn frame would.
    assert_eq!(shown_buttons(&ui).len(), 1);
    wait(400);
    assert_eq!(shown_buttons(&ui).len(), 1);
    let position = LogicalPosition::new(5.0, 5.0);
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    assert_eq!(shown_buttons(&ui).len(), 1);
    wait(100);
    assert_eq!(shown_buttons(&ui).len(), 1, "still fading");
    wait(400);
    assert!(shown_buttons(&ui).is_empty(), "gone once faded");
}
