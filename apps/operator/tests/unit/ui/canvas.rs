//! The slide editor's canvas: presses and drags on a text box.

use super::support::wait;
use crate::ui::{self, AppWindow, Editor, EditorElement};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

/// Something the editor's canvas told the app.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Heard {
    StartTyping,
    Press,
    Drag,
    Move,
}

/// The Edit tab with one text box filling the slide.
struct Canvas {
    ui: AppWindow,
    heard: Rc<RefCell<Vec<Heard>>>,
}

/// A point on the canvas, well inside the slide.
const SPOT: (f32, f32) = (620.0, 450.0);

impl Canvas {
    fn new() -> Self {
        i_slint_backend_testing::init_no_event_loop();
        let ui = AppWindow::new().expect("the UI loads");
        ui.window().set_size(LogicalSize::new(1400.0, 900.0));
        ui.show().expect("shows");
        ui.global::<ui::Navigation>().set_current_tab(1);
        let elements = Rc::new(VecModel::from(vec![EditorElement {
            width: 1920,
            height: 1080,
            text: "Amazing grace how sweet the sound".into(),
            ..Default::default()
        }]));
        let heard = Rc::new(RefCell::new(Vec::new()));
        let hear = |what| {
            let heard = heard.clone();
            move || heard.borrow_mut().push(what)
        };
        let editor = ui.global::<Editor>();
        editor.set_elements(elements.clone().into());
        editor.set_current_slide(0);
        let (started, window) = (hear(Heard::StartTyping), ui.as_weak());
        editor.on_start_typing(move |index, _, _| {
            started();
            window.unwrap().global::<Editor>().set_typing(index);
        });
        let pressed = hear(Heard::Press);
        editor.on_caret_press(move |_, _, _| pressed());
        let dragged = hear(Heard::Drag);
        editor.on_caret_drag(move |_, _| dragged());
        let moved = hear(Heard::Move);
        editor.on_move_element(move |index, x, y, _| {
            moved();
            let index = usize::try_from(index).expect("an element");
            let mut element = elements.row_data(index).expect("an element");
            (element.x, element.y) = (x, y);
            elements.set_row_data(index, element);
        });
        let canvas = Self { ui, heard };
        canvas.wait(20);
        canvas
    }

    fn wait(&self, milliseconds: u64) {
        wait(milliseconds);
    }

    /// The mouse goes to `SPOT` moved by (`x`, `y`) points.
    fn go(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(SPOT.0 + x, SPOT.1 + y);
        let window = self.ui.window();
        window.dispatch_event(WindowEvent::PointerMoved { position });
        self.wait(10);
    }

    fn press(&self, x: f32, y: f32) {
        self.go(x, y);
        self.ui
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(SPOT.0 + x, SPOT.1 + y),
                button: PointerEventButton::Left,
            });
        self.wait(30);
    }

    fn release(&self, x: f32, y: f32) {
        self.ui
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(SPOT.0 + x, SPOT.1 + y),
                button: PointerEventButton::Left,
            });
        self.wait(60);
    }

    fn click(&self) {
        self.press(0.0, 0.0);
        self.release(0.0, 0.0);
    }

    /// What the app heard since the last call.
    fn heard(&self) -> Vec<Heard> {
        std::mem::take(&mut *self.heard.borrow_mut())
    }
}

/// Every second press, and most drags, were lost: the `FocusScope` over the
/// text took them to get the keys (ADR-0006).
#[test]
fn every_press_and_drag_on_typed_text_arrives() {
    let canvas = Canvas::new();
    canvas.click();
    canvas.click();
    assert_eq!(canvas.heard(), [Heard::StartTyping]);
    for click in 3..8 {
        canvas.click();
        assert_eq!(canvas.heard(), [Heard::Press], "click {click}");
    }
    for drag in 1..4 {
        canvas.press(0.0, 0.0);
        canvas.go(2.0, 0.0);
        assert_eq!(canvas.heard(), [Heard::Press], "a wobble in drag {drag}");
        canvas.go(40.0, 0.0);
        canvas.release(40.0, 0.0);
        assert_eq!(canvas.heard(), [Heard::Drag], "drag {drag}");
    }
}

#[test]
fn a_shaky_double_click_types_without_moving_the_box() {
    let canvas = Canvas::new();
    canvas.press(0.0, 0.0);
    canvas.go(2.0, 1.0);
    canvas.release(2.0, 1.0);
    canvas.press(2.0, 1.0);
    canvas.go(4.0, 2.0);
    canvas.release(4.0, 2.0);
    assert_eq!(canvas.heard(), [Heard::StartTyping]);
}

#[test]
fn a_drag_moves_the_box_all_the_way() {
    let canvas = Canvas::new();
    canvas.press(0.0, 0.0);
    canvas.go(2.0, 0.0);
    assert_eq!(canvas.heard(), [], "not yet a drag");
    canvas.go(50.0, 0.0);
    canvas.go(51.0, 0.0);
    canvas.go(52.0, 0.0);
    canvas.release(52.0, 0.0);
    assert_eq!(canvas.heard(), [Heard::Move; 3], "then every step counts");
}

/// Someone else holds the box while mirroring (ADR-0024).
#[test]
fn a_box_someone_else_holds_can_not_be_typed_in_or_moved() {
    let canvas = Canvas::new();
    let elements = canvas.ui.global::<Editor>().get_elements();
    let mut element = elements.row_data(0).expect("the box");
    element.held = true;
    elements.set_row_data(0, element);
    canvas.wait(20);
    canvas.click();
    canvas.click();
    canvas.press(0.0, 0.0);
    canvas.go(50.0, 0.0);
    canvas.release(50.0, 0.0);
    assert_eq!(canvas.heard(), []);
}
