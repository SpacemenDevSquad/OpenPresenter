//! Set Label in a slide's right-click menu, and its New Label pop-out.

use super::support::{click_at, wait, window};
use crate::ui::{self, AppWindow, ItemData, RecentLabel, SlideData, SlideLabels};
use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

/// Show with one slide, and these recent labels; opening New Label… is
/// answered as the controller does.
fn show_with_labels(names: &[&str]) -> (AppWindow, Rc<RefCell<Vec<String>>>) {
    let ui = window(1400.0, 900.0);
    let item = ItemData {
        slides: Rc::new(VecModel::from(vec![SlideData::default()])).into(),
        ..Default::default()
    };
    let show = ui.global::<ui::Show>();
    show.set_items(Rc::new(VecModel::from(vec![item])).into());
    let labels = ui.global::<SlideLabels>();
    let recent: Vec<_> = names
        .iter()
        .map(|name| RecentLabel {
            name: (*name).into(),
            ..Default::default()
        })
        .collect();
    labels.set_recent(Rc::new(VecModel::from(recent)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (note, window) = (heard.clone(), ui.as_weak());
    show.on_slide_action(move |action, slide| {
        note.borrow_mut()
            .push(format!("action {action} on {slide}"));
        if action == 5 {
            let window = window.unwrap();
            let labels = window.global::<SlideLabels>();
            labels.set_name("Verse 1".into());
            labels.set_color(slint::Color::from_rgb_u8(0x8B, 0x5C, 0xF6));
            labels.set_hex("#8B5CF6".into());
            labels.set_serial(labels.get_serial() + 1);
        }
    });
    // Any key the show hears is Next Slide.
    ui.global::<ui::Commands>()
        .on_pressed(|asked| asked == "next-slide");
    let note = heard.clone();
    show.on_next(move || note.borrow_mut().push("next slide".into()));
    let (note, window) = (heard.clone(), ui.as_weak());
    labels.on_add(move || {
        let name = window.unwrap().global::<SlideLabels>().get_name();
        note.borrow_mut().push(format!("add {name}"));
    });
    let note = heard.clone();
    labels.on_color_picked(move |color| {
        note.borrow_mut().push(format!("red {:02X}", color.red()));
    });
    ui.show().expect("shows");
    wait(50);
    (ui, heard)
}

fn press(ui: &AppWindow, key: impl Into<SharedString>) {
    let text = key.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

/// Right-clicks the slide and goes `down` from the top of Set Label.
fn choose(ui: &AppWindow, down: usize) {
    let slide = card(ui);
    let position = LogicalPosition::new(slide.x + 30.0, slide.y + 30.0);
    let button = PointerEventButton::Right;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        ui.window().dispatch_event(event);
        wait(20);
    }
    // Add, Duplicate, Copy, Paste, Set Label.
    for _ in 0..5 {
        press(ui, Key::DownArrow);
    }
    press(ui, Key::RightArrow);
    for _ in 0..down {
        press(ui, Key::DownArrow);
    }
    press(ui, Key::Return);
    wait(50);
}

/// The slide's corner in the window.
fn card(ui: &AppWindow) -> LogicalPosition {
    ElementHandle::find_by_element_type_name(ui, "SlideCard")
        .next()
        .expect("a slide")
        .absolute_position()
}

fn popout_open(ui: &AppWindow) -> bool {
    ElementHandle::find_by_element_type_name(ui, "ColorSquare")
        .next()
        .is_some()
}

#[test]
fn set_label_lists_the_recent_labels_then_new_label() {
    let (ui, heard) = show_with_labels(&["Chorus", "Bridge"]);
    choose(&ui, 1);
    choose(&ui, 2);
    assert_eq!(heard.take(), ["action 10 on 0", "action 11 on 0"]);
    assert!(!popout_open(&ui), "a recent label is set at once");
    press(&ui, Key::PageDown);
    assert_eq!(heard.take(), ["next slide"], "the show has its keys back");
    choose(&ui, 3);
    assert_eq!(heard.take(), ["action 5 on 0"]);
    assert!(popout_open(&ui));
}

#[test]
fn set_label_has_only_new_label_before_any_is_used() {
    let (ui, heard) = show_with_labels(&[]);
    choose(&ui, 1);
    assert_eq!(heard.take(), ["action 5 on 0"]);
}

#[test]
fn the_popout_adds_on_enter_and_drops_everything_when_left() {
    let (ui, heard) = show_with_labels(&[]);
    // The old name is selected: typing replaces it, and Enter adds it.
    choose(&ui, 1);
    press(&ui, "T");
    press(&ui, "a");
    press(&ui, "g");
    press(&ui, Key::Return);
    assert_eq!(heard.take(), ["action 5 on 0", "add Tag"]);
    assert!(!popout_open(&ui));
    // The show has its keys back.
    press(&ui, Key::RightArrow);
    assert_eq!(heard.take(), ["next slide"]);

    // Escape, and a click beside it, change nothing; nor do the show's keys
    // work while it is open.
    choose(&ui, 1);
    press(&ui, Key::PageDown);
    press(&ui, Key::Escape);
    assert!(!popout_open(&ui));
    choose(&ui, 1);
    click_at(ui.window(), LogicalPosition::new(900.0, 880.0), 20);
    assert!(!popout_open(&ui));
    assert_eq!(heard.take(), ["action 5 on 0", "action 5 on 0"]);

    // Without a name there is nothing to add.
    choose(&ui, 1);
    press(&ui, Key::Backspace);
    press(&ui, Key::Return);
    assert!(popout_open(&ui));
    press(&ui, Key::Escape);
    assert_eq!(heard.take(), ["action 5 on 0"]);
}

#[test]
fn the_popouts_square_and_button_can_be_clicked() {
    let (ui, heard) = show_with_labels(&[]);
    choose(&ui, 1);
    let slide = card(&ui);
    let height = ElementHandle::find_by_element_type_name(&ui, "SlideCard")
        .next()
        .expect("a slide")
        .size()
        .height;
    // Under the slide, but inside the window.
    let (left, top) = (slide.x, (slide.y + height + 4.0).min(900.0 - 384.0 - 8.0));
    let click = |x: f32, y: f32| {
        click_at(ui.window(), LogicalPosition::new(left + x, top + y), 20);
    };
    // White, in the corner of the square.
    click(13.0, 57.0);
    click(116.0, 356.0);
    let heard = heard.take();
    assert_eq!(heard.first().map(String::as_str), Some("action 5 on 0"));
    assert!(heard[1].starts_with("red F"), "{heard:?}");
    assert_eq!(heard.last().map(String::as_str), Some("add Verse 1"));
    assert!(!popout_open(&ui));
}
