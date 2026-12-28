//! Settings → Connections → Mirroring, and the dialog that connects to a
//! master.

use super::support::{wait, window};
use crate::ui::{self, AppWindow, RemoteDeviceRow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn open_settings() -> AppWindow {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_connections(2);
    ui
}

fn in_section(ui: &AppWindow, section: &str, role: AccessibleRole, label: &str) -> ElementHandle {
    let wanted = label.to_owned();
    ElementHandle::find_by_element_type_name(ui, section)
        .next()
        .unwrap_or_else(|| panic!("the {section} section"))
        .query_descendants()
        .match_predicate(move |element| {
            element.accessible_role() == Some(role)
                && element.accessible_label().as_deref() == Some(&wanted)
        })
        .find_first()
        .unwrap_or_else(|| panic!("{label} in {section}"))
}

#[test]
fn a_paired_mirror_can_be_removed() {
    let ui = open_settings();
    let settings = ui.global::<ui::MirroringSettings>();
    let rows = vec![RemoteDeviceRow {
        id: 0,
        name: "Sound Booth".into(),
        connected: true,
        pairing_code: "".into(),
        connection: -1,
    }];
    settings.set_devices(Rc::new(VecModel::from(rows)).into());
    let removed = Rc::new(RefCell::new(Vec::new()));
    let note = removed.clone();
    settings.on_remove_device(move |index| note.borrow_mut().push(index));
    ui.show().expect("shows");
    wait(50);
    in_section(&ui, "MirroringOptions", AccessibleRole::Button, "Remove")
        .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*removed.borrow(), [0]);
}

#[test]
fn mirroring_is_switched_on_in_its_section() {
    let ui = open_settings();
    let settings = ui.global::<ui::MirroringSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_set_allowed(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    in_section(
        &ui,
        "MirroringOptions",
        AccessibleRole::Checkbox,
        "Allow mirroring",
    )
    .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), [true]);
}

#[test]
fn the_dialog_connects_to_the_address_typed() {
    let ui = window(1400.0, 900.0);
    let mirroring = ui.global::<ui::Mirroring>();
    mirroring.set_host("192.168.1.20".into());
    mirroring.set_port("8543".into());
    mirroring.set_dialog_open(true);
    let asked = Rc::new(RefCell::new(Vec::new()));
    let note = asked.clone();
    mirroring
        .on_connect(move |host, port| note.borrow_mut().push((host.to_string(), port.to_string())));
    ui.show().expect("shows");
    wait(50);
    in_section(&ui, "MirrorDialog", AccessibleRole::Button, "Connect")
        .invoke_accessible_default_action();
    wait(20);
    assert_eq!(
        *asked.borrow(),
        [("192.168.1.20".to_owned(), "8543".to_owned())]
    );
}

#[test]
fn while_pairing_the_dialog_pairs_with_the_password_typed() {
    let ui = window(1400.0, 900.0);
    let mirroring = ui.global::<ui::Mirroring>();
    mirroring.set_code("042-917".into());
    mirroring.set_needs_password(true);
    mirroring.set_password("hymns".into());
    mirroring.set_dialog_open(true);
    let asked = Rc::new(RefCell::new(Vec::new()));
    let note = asked.clone();
    mirroring.on_pair(move |password| note.borrow_mut().push(password.to_string()));
    ui.show().expect("shows");
    wait(50);
    in_section(&ui, "MirrorDialog", AccessibleRole::Button, "Pair")
        .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*asked.borrow(), ["hymns"]);
}

fn buttons_named(ui: &AppWindow, label: &str) -> usize {
    ElementHandle::find_by_accessible_label(ui, label)
        .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .count()
}

#[test]
fn a_mirror_has_no_library_overlays_or_macros_tab() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Library>().set_open(true);
    ui.show().expect("shows");
    wait(50);
    for label in ["Library", "Overlays"] {
        assert!(buttons_named(&ui, label) > 0, "{label} before mirroring");
    }
    // The Macros tab, and the quick menu's Macros.
    let macros_before = buttons_named(&ui, "Macros");
    ui.global::<ui::Mirroring>().set_joined(true);
    wait(50);
    for label in ["Library", "Overlays"] {
        assert_eq!(buttons_named(&ui, label), 0, "{label} on a mirror");
    }
    assert_eq!(buttons_named(&ui, "Macros"), macros_before - 1);
    assert!(buttons_named(&ui, "Playlist") > 0);
    assert!(buttons_named(&ui, "Reflow") > 0);
}

#[test]
fn a_mirror_uses_the_master_s_timers_but_makes_none() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_side_tab(2);
    ui.show().expect("shows");
    wait(50);
    assert_eq!(buttons_named(&ui, "New Timer"), 1);
    ui.global::<ui::Mirroring>().set_joined(true);
    wait(50);
    assert_eq!(buttons_named(&ui, "New Timer"), 0);
}

#[test]
fn live_control_for_mirrors_is_switched_in_its_section() {
    let ui = open_settings();
    let settings = ui.global::<ui::MirroringSettings>();
    settings.set_live_control(true);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_set_live_control(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    in_section(
        &ui,
        "MirroringOptions",
        AccessibleRole::Checkbox,
        "Allow mirrored users to control live slides",
    )
    .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), [false]);
}
