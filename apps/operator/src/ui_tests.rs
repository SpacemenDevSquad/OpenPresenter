//! Clicks through the real UI files, with Slint's testing backend: no
//! window, and a clock the test moves. For bugs that are in how the UI
//! passes events on, which the controller's own tests can't see.

use crate::ui;
use crate::ui::{
    AppWindow, Editor, EditorElement, ItemData, PlaylistRow, ReflowRow, Sizes, SlideData,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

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
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(milliseconds));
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

/// Clicks the one button with this name.
fn click_named(ui: &AppWindow, name: &str) {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    let found: Vec<_> = ElementHandle::find_by_accessible_label(ui, name)
        .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    let [control] = found.as_slice() else {
        panic!("{} buttons are called {name}", found.len());
    };
    let (corner, size) = (control.absolute_position(), control.size());
    let position = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        ui.window().dispatch_event(event);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
    }
}

#[test]
fn the_top_bar_and_boxed_switches_change_what_is_shown() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    // The smallest window: everything must still fit and be clickable.
    ui.window().set_size(LogicalSize::new(820.0, 520.0));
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
fn dragging_beside_a_sidebar_resizes_it_within_limits() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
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
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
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
fn slides_fill_their_row_with_as_many_as_chosen() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
    ui.global::<ui::Library>().set_open(true);
    let slides: Vec<_> = (0..6)
        .map(|index| SlideData {
            index,
            ..Default::default()
        })
        .collect();
    let item = ItemData {
        slides: Rc::new(VecModel::from(slides)).into(),
        ..Default::default()
    };
    ui.global::<ui::Show>()
        .set_items(Rc::new(VecModel::from(vec![item])).into());
    ui.show().expect("shows");
    let sizes = ui.global::<Sizes>();
    for left in [300.0, 430.0] {
        sizes.set_show_left(left);
        // The center, without its edge and padding.
        let row = 1400.0 - left - 320.0 - 4.0 * 8.0 - 2.0 - 28.0;
        for count in 2..=5 {
            sizes.set_slides_in_row(count);
            let width =
                i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "SlideCard")
                    .next()
                    .expect("a slide")
                    .size()
                    .width;
            let filled = width * count as f32 + 12.0 * (count - 1) as f32;
            assert!(
                filled <= row && filled > row - count as f32,
                "{count} in a row fill {filled} of {row}"
            );
        }
    }
}

#[test]
fn delete_slide_break_joins_the_slide_being_typed_in() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
    ui.global::<ui::Library>().set_open(true);
    ui.global::<ui::Navigation>().set_sidebar_tab(2);
    let row = |slide, joins| ReflowRow {
        slide,
        joins,
        first: true,
        text: "Amazing grace".into(),
        ..Default::default()
    };
    let reflow = ui.global::<ui::Reflow>();
    reflow.set_rows(Rc::new(VecModel::from(vec![row(0, false), row(1, true)])).into());
    let joined = Rc::new(RefCell::new(Vec::new()));
    let heard = joined.clone();
    reflow.on_delete_break(move |row| heard.borrow_mut().push(row));
    ui.show().expect("shows");
    let type_in = |row| {
        reflow.set_focus_row(row);
        reflow.set_focus_serial(reflow.get_focus_serial() + 1);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    };
    type_in(0);
    click_named(&ui, "Delete Slide Break");
    assert!(joined.borrow().is_empty(), "nothing before the first slide");
    type_in(1);
    click_named(&ui, "Delete Slide Break");
    assert_eq!(*joined.borrow(), [1]);
}

#[test]
fn windows_have_a_plain_color_under_the_haze() {
    // With a gradient as the window's own background, Slint's renderer
    // doesn't clear the mask that lines are drawn with, and icons and
    // outlines flash while the window is resized. That needs a real window
    // to see, so this only checks how the windows are written.
    for file in [
        include_str!("../ui/app.slint"),
        include_str!("../ui/playback.slint"),
    ] {
        let (_, window) = file.split_once("inherits Window {").expect("a window");
        let (_, background) = window.split_once("    background: ").expect("a background");
        assert!(background.starts_with("Theme.window;"), "{background:.40}");
    }
}

#[test]
fn renaming_types_over_the_name_in_its_place() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
    ui.global::<ui::Library>().set_open(true);
    ui.global::<ui::Navigation>().set_sidebar_tab(1);
    let row = |title: &str, divider| PlaylistRow {
        title: title.into(),
        divider,
        ..Default::default()
    };
    let rows = vec![row("Worship", true), row("Amazing Grace", false)];
    let playlist = ui.global::<ui::Playlist>();
    playlist.set_entries(Rc::new(VecModel::from(rows)).into());
    let renamed = Rc::new(RefCell::new(Vec::new()));
    let heard = renamed.clone();
    playlist.on_rename(move |row, name| heard.borrow_mut().push((row, name.to_string())));
    ui.show().expect("shows");
    let rename = |row, keys: &[slint::SharedString]| {
        playlist.set_renaming(row);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
        for text in keys {
            for event in [
                WindowEvent::KeyPressed { text: text.clone() },
                WindowEvent::KeyReleased { text: text.clone() },
            ] {
                ui.window().dispatch_event(event);
            }
        }
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
        assert_eq!(playlist.get_renaming(), -1);
    };
    // The whole name is marked: the first letter replaces it.
    rename(0, &["H".into(), "i".into(), Key::Return.into()]);
    rename(1, &["N".into(), Key::Return.into()]);
    rename(1, &["X".into(), Key::Escape.into()]);
    assert_eq!(
        *renamed.borrow(),
        [(0, "Hi".to_string()), (1, "N".to_string())]
    );
}

#[test]
fn the_divider_color_picker_applies_at_once_and_tells_when_it_closes() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
    ui.global::<ui::Library>().set_open(true);
    let divider = ItemData {
        title: "Worship".into(),
        divider: true,
        ..Default::default()
    };
    ui.global::<ui::Show>()
        .set_items(Rc::new(VecModel::from(vec![divider])).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    let playlist = ui.global::<ui::Playlist>();
    playlist.on_change_divider_color(move |index| note.borrow_mut().push(format!("open {index}")));
    let note = heard.clone();
    playlist.on_divider_color_picked(move |color| {
        note.borrow_mut().push(format!(
            "{:02X}{:02X}{:02X}",
            color.red(),
            color.green(),
            color.blue()
        ));
    });
    let note = heard.clone();
    playlist.on_divider_color_done(move || note.borrow_mut().push("done".into()));
    ui.show().expect("shows");
    let click = |x: f32, y: f32| {
        let (position, button) = (LogicalPosition::new(x, y), PointerEventButton::Left);
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            ui.window().dispatch_event(event);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
        }
    };
    playlist.invoke_pick_divider_color(0, 400.0, 200.0);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    // The square's top left corner is nearly white, its bottom nearly
    // black.
    click(413.0, 213.0);
    click(500.0, 411.0);
    // Beside the picker.
    click(900.0, 700.0);
    assert_eq!(*heard.borrow(), ["open 0", "FEFDFD", "010101", "done"]);
}

#[test]
fn a_drop_down_opens_and_chooses() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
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
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            ui.window().dispatch_event(event);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
        }
    };
    click(size.height / 2.0);
    // The second row of the list under it.
    click(size.height + 4.0 + 6.0 + 28.0 + 14.0);
    assert_eq!(library.get_filter_index(), 1);
}

#[test]
fn a_text_field_takes_typing_and_a_checkbox_ticks() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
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
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            window.dispatch_event(event);
        }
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

#[test]
fn props_are_listed_and_clicked_as_a_list_or_a_grid() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(1400.0, 900.0));
    let props = ui.global::<crate::ui::Props>();
    let opened = Rc::new(RefCell::new(0));
    let heard = opened.clone();
    props.on_opened(move || *heard.borrow_mut() += 1);
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let heard = clicked.clone();
    props.on_clicked(move |index| heard.borrow_mut().push(index));
    ui.show().expect("shows");
    click_named(&ui, "Props");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    let entry = |name: &str| crate::ui::PropEntry {
        name: name.into(),
        ..Default::default()
    };
    props.set_entries(Rc::new(VecModel::from(vec![entry("Logo"), entry("Lower Third")])).into());
    for grid in [false, true] {
        ui.global::<crate::ui::QuickMenu>().set_props_grid(grid);
        click_named(&ui, "Lower Third");
        click_named(&ui, "Logo");
    }
    assert_eq!(*opened.borrow(), 1);
    assert_eq!(*clicked.borrow(), [1, 0, 1, 0]);
}

#[test]
fn the_settings_sidebar_scrolls_in_a_low_window() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(820.0, 520.0));
    let navigation = ui.global::<ui::Navigation>();
    navigation.set_current_tab(3);
    ui.show().expect("shows");
    let last = || {
        let entry =
            i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "SidebarEntry")
                .last()
                .expect("an entry");
        (entry.absolute_position(), entry.size())
    };
    let position = LogicalPosition::new(100.0, 400.0);
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -500.0,
    });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(500));
    let (corner, size) = last();
    assert!(corner.y + size.height < 520.0, "Credits is in view");
    let position = LogicalPosition::new(corner.x + 20.0, corner.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        ui.window().dispatch_event(event);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(200));
    }
    assert_eq!(navigation.get_settings_page(), 3);
}
