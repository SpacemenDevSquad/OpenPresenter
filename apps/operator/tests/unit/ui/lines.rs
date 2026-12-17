//! Clicking and dragging a line on the slide.

use super::support::{click_at, wait, window};
use crate::ui::{self, AppWindow, Editor, EditorElement, LinePiece, Looks, PointPlace};
use i_slint_backend_testing::ElementHandle;
use model::{Line, LinePoint, SlideSize};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

/// The Edit tab with a line from (200, 200) to (1000, 600) in front of a
/// rectangle filling the slide, and what the app would do with it.
struct Canvas {
    ui: AppWindow,
    line: Rc<RefCell<Line>>,
    elements: Rc<VecModel<EditorElement>>,
    heard: Rc<RefCell<Vec<String>>>,
    /// The points pressed, and whether with ⌘.
    pressed: Rc<RefCell<Vec<(i32, bool)>>>,
}

impl Canvas {
    fn new() -> Self {
        let ui = window(1400.0, 900.0);
        ui.show().expect("shows");
        ui.global::<ui::Navigation>().set_current_tab(1);
        let mut line = Line::new_on(SlideSize::WIDESCREEN);
        line.set_points(&[LinePoint { x: 200, y: 200 }, LinePoint { x: 1000, y: 600 }]);
        let line = Rc::new(RefCell::new(line));
        let rectangle = EditorElement {
            kind: 1,
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        let elements = Rc::new(VecModel::from(vec![rectangle.clone(), rectangle]));
        let heard = Rc::new(RefCell::new(Vec::new()));
        let editor = ui.global::<Editor>();
        editor.set_elements(elements.clone().into());
        editor.set_current_slide(0);
        let (pieces, points) = (Rc::new(VecModel::default()), Rc::new(VecModel::default()));
        let show = {
            let (line, elements) = (line.clone(), elements.clone());
            Rc::new(move |selected: bool| {
                let line = line.borrow();
                let row = EditorElement {
                    kind: 12,
                    x: line.frame.x,
                    y: line.frame.y,
                    width: line.frame.width as i32,
                    height: line.frame.height as i32,
                    selected,
                    pieces: pieces.clone().into(),
                    points: points.clone().into(),
                    ..Default::default()
                };
                update(&pieces, line.curve(12).windows(2).map(piece).collect());
                update(
                    &points,
                    line.points().into_iter().map(shown_point).collect(),
                );
                elements.set_row_data(1, row);
            })
        };
        show(false);
        let (note, shown, window) = (heard.clone(), show.clone(), ui.as_weak());
        editor.on_select_element(move |index| {
            note.borrow_mut().push(format!("select {index}"));
            let selected = index == 1;
            let window = window.unwrap();
            window.global::<Editor>().set_selected_count(1);
            shown(selected);
        });
        let (note, moved, shown) = (heard.clone(), line.clone(), show.clone());
        editor.on_move_element(move |index, x, y, _| {
            note.borrow_mut().push(format!("move {index}"));
            let mut line = moved.borrow_mut();
            (line.frame.x, line.frame.y) = (x, y);
            drop(line);
            shown(true);
        });
        let note = heard.clone();
        editor.on_finish_change(move || note.borrow_mut().push("finish".into()));
        let looks = ui.global::<Looks>();
        let (bent, shown) = (line.clone(), show.clone());
        looks.on_add_line_point(move |_, x, y| {
            bent.borrow_mut().add_point(LinePoint { x, y });
            shown(true);
        });
        let (bent, shown) = (line.clone(), show.clone());
        looks.on_move_line_point(move |_, point, x, y, _, _| {
            let mut points = bent.borrow().points();
            points[point as usize] = LinePoint { x, y };
            bent.borrow_mut().set_points(&points);
            shown(true);
        });
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let note = pressed.clone();
        looks.on_select_line_point(move |_, point, toggle| {
            note.borrow_mut().push((point, toggle));
        });
        wait(50);
        Self {
            ui,
            line,
            elements,
            heard,
            pressed,
        }
    }

    /// Where (`x`, `y`) on the slide is in the window.
    fn at(&self, x: i32, y: i32) -> LogicalPosition {
        let slide = ElementHandle::find_by_element_type_name(&self.ui, "EditedSlide")
            .next()
            .expect("the slide");
        let (corner, scale) = (slide.absolute_position(), slide.size().width / 1920.0);
        LogicalPosition::new(corner.x + x as f32 * scale, corner.y + y as f32 * scale)
    }

    fn click(&self, x: i32, y: i32) {
        click_at(self.ui.window(), self.at(x, y), 10);
    }

    /// Long enough that the next click isn't a double-click.
    fn pause(&self) {
        wait(2000);
    }

    fn drag(&self, from: (i32, i32), to: (i32, i32)) {
        let window = self.ui.window();
        let button = PointerEventButton::Left;
        let position = self.at(from.0, from.1);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        wait(20);
        for step in 1..=5 {
            let part = |from: i32, to: i32| from + (to - from) * step / 5;
            let position = self.at(part(from.0, to.0), part(from.1, to.1));
            window.dispatch_event(WindowEvent::PointerMoved { position });
            wait(20);
        }
        let position = self.at(to.0, to.1);
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        wait(20);
    }

    fn points(&self) -> Vec<(i32, i32)> {
        let points = self.line.borrow().points();
        points.iter().map(|point| (point.x, point.y)).collect()
    }

    fn heard(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.borrow_mut())
    }
}

/// ⌘ only changes what is selected: the drag that follows moves nothing.
#[test]
fn a_press_with_command_held_adds_a_point_to_the_selection() {
    let canvas = Canvas::new();
    canvas.click(600, 400);
    canvas.pause();
    let window = canvas.ui.window();
    let command = || slint::platform::Key::Control.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: command() });
    canvas.click(200, 200);
    canvas.drag((1000, 600), (1500, 300));
    window.dispatch_event(WindowEvent::KeyReleased { text: command() });
    assert_eq!(*canvas.pressed.borrow(), [(0, true), (1, true)]);
    assert_eq!(canvas.points(), [(200, 200), (1000, 600)]);
}

fn piece(ends: &[(f32, f32)]) -> LinePiece {
    let along = (ends[1].0 - ends[0].0, ends[1].1 - ends[0].1);
    LinePiece {
        x: (ends[0].0 + ends[1].0) / 2.0,
        y: (ends[0].1 + ends[1].1) / 2.0,
        length: along.0.hypot(along.1),
        angle: along.1.atan2(along.0).to_degrees(),
    }
}

fn shown_point(point: LinePoint) -> PointPlace {
    PointPlace {
        x: point.x,
        y: point.y,
        selected: false,
    }
}

/// As the controller does it: in place when the count is the same.
fn update<T: Clone + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        return model.set_vec(rows);
    }
    for (index, row) in rows.into_iter().enumerate() {
        model.set_row_data(index, row);
    }
}

/// Within a few slide pixels: the window's are larger.
#[track_caller]
fn assert_near(found: (i32, i32), wanted: (i32, i32)) {
    let near = found.0.abs_diff(wanted.0) <= 4 && found.1.abs_diff(wanted.1) <= 4;
    assert!(near, "{found:?} is not at {wanted:?}");
}

#[test]
fn a_line_is_clicked_only_where_it_is() {
    let canvas = Canvas::new();
    canvas.click(900, 250);
    assert_eq!(canvas.heard(), ["select 0"], "the corner it doesn't reach");
    canvas.pause();
    canvas.click(600, 400);
    assert_eq!(canvas.heard(), ["select 1"]);
    assert_eq!(canvas.points().len(), 2, "the first click only selects");
}

#[test]
fn a_click_makes_a_point_that_bends_the_line() {
    let canvas = Canvas::new();
    canvas.click(600, 400);
    canvas.pause();
    canvas.click(600, 400);
    assert_eq!(canvas.points().len(), 3);
    assert_near(canvas.points()[1], (600, 400));
    canvas.pause();
    canvas.drag((600, 400), (500, 800));
    assert_near(canvas.points()[1], (500, 800));
    assert_eq!(canvas.points()[0], (200, 200), "the ends stay");
    assert!(canvas.heard().contains(&"finish".to_string()));
    canvas.drag((1000, 600), (1500, 300));
    assert_near(canvas.points()[2], (1500, 300));
    assert_eq!(*canvas.pressed.borrow(), [(1, false), (2, false)]);
}

#[test]
fn a_double_click_on_the_line_leaves_the_new_point() {
    let canvas = Canvas::new();
    canvas.click(600, 400);
    canvas.pause();
    canvas.click(600, 400);
    canvas.click(600, 400);
    assert_eq!(canvas.points().len(), 3);
}

#[test]
fn dragging_the_line_moves_all_of_it() {
    let canvas = Canvas::new();
    canvas.drag((400, 300), (600, 500));
    let heard = canvas.heard();
    assert_eq!(heard.first().map(String::as_str), Some("select 1"));
    assert_eq!(heard.last().map(String::as_str), Some("finish"));
    assert_near(canvas.points()[0], (400, 400));
    assert_near(canvas.points()[1], (1200, 800));
    assert_eq!(canvas.points().len(), 2, "a drag makes no point");
    assert!(canvas.elements.row_data(1).expect("the line").selected);
}
