//! The color pop-out's gradient, in the editor's toolbar.

use super::support::{click_at, wait, window};
use crate::ui::{self, Editor, Looks};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_popout_turns_a_color_into_a_gradient() {
    let ui = window(1400.0, 1400.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_current_slide(0);
    editor.set_selected_kind(1);
    editor.set_selected_count(1);
    editor.set_fill_hex("#3B6BFF".into());
    let looks = ui.global::<Looks>();
    looks.set_fill_gradient_allowed(true);
    looks.set_fill_angle("90".into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (note, window) = (heard.clone(), ui.as_weak());
    looks.on_set_gradient(move |target, on| {
        note.borrow_mut().push(format!("{target} {on}"));
        let window = window.unwrap();
        let looks = window.global::<Looks>();
        looks.set_fill_end(slint::Color::from_rgb_u8(0, 0, 0));
        looks.set_fill_end_hex("#000000".into());
    });
    let note = heard.clone();
    looks.on_set_gradient_color(move |target, color| {
        note.borrow_mut()
            .push(format!("{target} end {:02X}", color.red()));
    });
    let note = heard.clone();
    looks.on_set_gradient_angle(move |target, text| {
        note.borrow_mut().push(format!("{target} angle {text}"));
    });
    let note = heard.clone();
    editor.on_set_color(move |target, color| {
        note.borrow_mut()
            .push(format!("{target} first {:02X}", color.red()));
    });
    ui.show().expect("shows");
    wait(50);
    let field =
        i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "ColorField")
            // After the slide label's.
            .nth(1)
            .expect("the background's color");
    let corner = field.absolute_position();
    let click = |x: f32, y: f32| {
        let position = LogicalPosition::new(corner.x + x, corner.y + y);
        click_at(ui.window(), position, 30);
    };
    click(16.0, 16.0);
    // From here, places in the pop-out, under the swatch.
    let (left, top) = popout_corner(corner.x, corner.y);
    let click = |x: f32, y: f32| {
        click_at(ui.window(), LogicalPosition::new(left + x, top + y), 30);
    };
    // The box turns it on; the square then picks the second color.
    click(21.0, 332.0);
    click(13.0, 13.0);
    // The first swatch goes back to the first color.
    click(164.0, 332.0);
    click(13.0, 13.0);
    // The angle applies as it is typed.
    click(160.0, 368.0);
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "5".into() });
    let heard = heard.borrow();
    assert_eq!(heard[..3], ["1 true", "1 end FE", "1 first FE"]);
    assert!(heard[3].starts_with("1 angle ") && heard[3].contains('5'));
}

/// Where the pop-out opens: under the swatch, but inside the window.
fn popout_corner(x: f32, y: f32) -> (f32, f32) {
    (x.min(1400.0 - 232.0), (y + 36.0).min(1400.0 - 396.0))
}
