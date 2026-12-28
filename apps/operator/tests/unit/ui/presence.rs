//! Mirroring news in the window (ADR-0024): toasts in the corner, the
//! others' faces in the top bar, and networking held off while mirroring.

use super::support::{wait, window};
use crate::ui::{self, ItemData, PersonIcon, ReflowRow, SlideData, ToastRow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::WindowEvent;
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_toast_goes_when_its_x_is_clicked() {
    let ui = window(1400.0, 900.0);
    let toasts = ui.global::<ui::Toasts>();
    let rows = vec![
        ToastRow {
            id: 4,
            text: "Sound Booth connected".into(),
        },
        ToastRow {
            id: 5,
            text: "Lobby left".into(),
        },
    ];
    toasts.set_shown(Rc::new(VecModel::from(rows)).into());
    let dismissed = Rc::new(RefCell::new(Vec::new()));
    let note = dismissed.clone();
    toasts.on_dismiss(move |id| note.borrow_mut().push(id));
    ui.show().expect("shows");
    wait(50);
    let buttons: Vec<ElementHandle> = ElementHandle::find_by_accessible_label(&ui, "Dismiss")
        .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    assert_eq!(buttons.len(), 2);
    buttons[1].invoke_accessible_default_action();
    wait(20);
    assert_eq!(*dismissed.borrow(), [5]);
}

#[test]
fn the_others_faces_show_their_names() {
    let ui = window(1400.0, 900.0);
    let faces = vec![
        PersonIcon {
            initials: "SB".into(),
            name: "Sound Booth".into(),
            color: Color::from_rgb_u8(0xF5, 0x9E, 0x0B),
        },
        PersonIcon {
            initials: "L".into(),
            name: "Lobby".into(),
            color: Color::from_rgb_u8(0x22, 0xC5, 0x5E),
        },
    ];
    ui.show().expect("shows");
    wait(50);
    assert_eq!(
        ElementHandle::find_by_accessible_label(&ui, "Sound Booth").count(),
        0
    );
    ui.global::<ui::Mirroring>()
        .set_people(Rc::new(VecModel::from(faces)).into());
    wait(50);
    for name in ["Sound Booth", "Lobby"] {
        assert_eq!(
            ElementHandle::find_by_accessible_label(&ui, name).count(),
            1,
            "{name}"
        );
    }
}

#[test]
fn networking_can_not_be_switched_while_mirroring() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_connections(0);
    let settings = ui.global::<ui::NetworkSettings>();
    settings.set_paused(true);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_set_listening(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    let switch = ElementHandle::find_by_accessible_label(&ui, "Listen on the network")
        .find(|element| element.accessible_role() == Some(AccessibleRole::Checkbox))
        .expect("the Networking switch");
    switch.invoke_accessible_default_action();
    wait(20);
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_slide_someone_else_has_open_shows_their_face() {
    let ui = window(1400.0, 900.0);
    let face = PersonIcon {
        initials: "SB".into(),
        name: "Sound Booth".into(),
        color: Color::from_rgb_u8(0xF5, 0x9E, 0x0B),
    };
    let slides = vec![
        SlideData {
            number: 1,
            ..Default::default()
        },
        SlideData {
            index: 1,
            number: 2,
            editing: true,
            editing_color: face.color,
            faces: ModelRc::new(VecModel::from(vec![face])),
            ..Default::default()
        },
    ];
    let items = vec![ItemData {
        title: "Amazing Grace".into(),
        slides: ModelRc::new(VecModel::from(slides)),
        ..Default::default()
    }];
    ui.global::<ui::Show>()
        .set_items(ModelRc::new(VecModel::from(items)));
    ui.show().expect("shows");
    wait(50);
    assert_eq!(
        ElementHandle::find_by_accessible_label(&ui, "Sound Booth").count(),
        1
    );
}

#[test]
fn a_reflow_box_someone_else_types_in_can_not_be_typed_in() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Library>().set_open(true);
    ui.global::<ui::Navigation>().set_sidebar_tab(2);
    let row = |slide, held| ReflowRow {
        slide,
        first: true,
        text: "Amazing grace".into(),
        held,
        held_color: Color::from_rgb_u8(0xF5, 0x9E, 0x0B),
        ..Default::default()
    };
    let reflow = ui.global::<ui::Reflow>();
    reflow.set_rows(Rc::new(VecModel::from(vec![row(0, true), row(1, false)])).into());
    let edited = Rc::new(RefCell::new(Vec::new()));
    let typing = Rc::new(RefCell::new(Vec::new()));
    let note = edited.clone();
    reflow.on_edited(move |row, _| note.borrow_mut().push(row));
    let note = typing.clone();
    reflow.on_typing(move |row, on| note.borrow_mut().push((row, on)));
    ui.show().expect("shows");
    let type_x_in = |row| {
        reflow.set_focus_row(row);
        reflow.set_focus_serial(reflow.get_focus_serial() + 1);
        wait(50);
        for event in [
            WindowEvent::KeyPressed { text: "x".into() },
            WindowEvent::KeyReleased { text: "x".into() },
        ] {
            ui.window().dispatch_event(event);
        }
        wait(50);
    };
    type_x_in(0);
    assert!(edited.borrow().is_empty(), "the held box took typing");
    type_x_in(1);
    assert_eq!(*edited.borrow(), [1]);
    // Typing there is told, so the box is held for the others.
    assert!(typing.borrow().contains(&(1, true)));
}
