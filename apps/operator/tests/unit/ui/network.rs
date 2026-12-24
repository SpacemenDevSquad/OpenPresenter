//! Settings → Connections → Networking and Remote Controller.

use super::support::{wait, window};
use crate::ui::{self, AppWindow, RemoteDeviceRow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn open(height: f32) -> AppWindow {
    let ui = window(1400.0, height);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_connections(0);
    ui
}

fn section(ui: &AppWindow, name: &str) -> ElementHandle {
    ElementHandle::find_by_element_type_name(ui, name)
        .next()
        .unwrap_or_else(|| panic!("the {name} section"))
}

fn control(ui: &AppWindow, section_name: &str, role: AccessibleRole, label: &str) -> ElementHandle {
    let label = label.to_owned();
    section(ui, section_name)
        .query_descendants()
        .match_predicate(move |element| {
            element.accessible_role() == Some(role)
                && (label.is_empty() || element.accessible_label().as_deref() == Some(&label))
        })
        .find_first()
        .unwrap_or_else(|| panic!("a {role:?} in {section_name}"))
}

#[test]
fn networking_turns_on_and_the_port_is_locked_while_listening() {
    let ui = open(2000.0);
    let settings = ui.global::<ui::NetworkSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_set_listening(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    let port = || control(&ui, "NetworkOptions", AccessibleRole::TextInput, "");
    assert_eq!(port().accessible_enabled(), Some(true));
    control(
        &ui,
        "NetworkOptions",
        AccessibleRole::Checkbox,
        "Listen on the network",
    )
    .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), [true]);
    settings.set_locked(true);
    wait(20);
    assert_eq!(port().accessible_enabled(), Some(false));
}

fn paired(id: i32, name: &str, connected: bool) -> RemoteDeviceRow {
    RemoteDeviceRow {
        id,
        name: name.into(),
        connected,
        pairing_code: "".into(),
        connection: -1,
    }
}

fn shown(ui: &AppWindow, text: &str) -> bool {
    let text = text.to_owned();
    section(ui, "RemoteOptions")
        .query_descendants()
        .match_predicate(move |element| element.accessible_label().as_deref() == Some(&text))
        .find_first()
        .is_some()
}

#[test]
fn paired_devices_are_renamed_in_place_and_removed() {
    let ui = open(2000.0);
    let settings = ui.global::<ui::NetworkSettings>();
    settings.set_devices(Rc::new(VecModel::from(vec![paired(4, "Phone", true)])).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings
        .on_rename_device(move |id, name| note.borrow_mut().push(format!("rename {id} {name}")));
    let note = heard.clone();
    settings.on_remove_device(move |id| note.borrow_mut().push(format!("remove {id}")));
    ui.show().expect("shows");
    wait(50);
    control(&ui, "RemoteOptions", AccessibleRole::Button, "Rename")
        .invoke_accessible_default_action();
    wait(50);
    // The name is typed over, then Enter saves it.
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "P".into() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text: "P".into() });
    let enter: slint::SharedString = Key::Return.into();
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: enter.clone(),
    });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text: enter });
    wait(20);
    assert_eq!(settings.get_renaming(), -1);
    control(&ui, "RemoteOptions", AccessibleRole::Button, "Remove")
        .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), ["rename 4 P", "remove 4"]);
}

#[test]
fn devices_say_whether_they_are_connected_or_pairing_and_a_pairing_can_be_stopped() {
    let ui = open(2000.0);
    let settings = ui.global::<ui::NetworkSettings>();
    let pairing = RemoteDeviceRow {
        id: -1,
        name: "iPhone".into(),
        connected: false,
        pairing_code: "042-917".into(),
        connection: 7,
    };
    let rows = vec![
        pairing,
        paired(1, "Lectern", true),
        paired(2, "Tablet", false),
    ];
    settings.set_devices(Rc::new(VecModel::from(rows)).into());
    let stopped = Rc::new(RefCell::new(Vec::new()));
    let note = stopped.clone();
    settings.on_stop_pairing(move |connection| note.borrow_mut().push(connection));
    ui.show().expect("shows");
    wait(50);
    assert!(shown(&ui, "PAIRING: 042-917"));
    assert!(shown(&ui, "Connected"));
    assert!(shown(&ui, "Disconnected"));
    let renames = section(&ui, "RemoteOptions")
        .query_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .match_predicate(|element| element.accessible_label().as_deref() == Some("Rename"))
        .find_all();
    assert_eq!(renames.len(), 2, "only paired devices are renamed");
    control(&ui, "RemoteOptions", AccessibleRole::Button, "Stop Pairing")
        .invoke_accessible_default_action();
    wait(20);
    assert_eq!(*stopped.borrow(), [7]);
}

#[test]
fn the_sidebar_jumps_to_remote_controller() {
    // Too low to show every section at once.
    let ui = open(600.0);
    ui.show().expect("shows");
    wait(50);
    // Only what is in view can be found.
    let remote_y = || {
        ElementHandle::find_by_element_type_name(&ui, "RemoteOptions")
            .next()
            .map(|element| element.absolute_position().y)
    };
    assert!(remote_y().is_none_or(|y| y >= 600.0));
    ui.global::<ui::Navigation>().invoke_jump_to_connections(2);
    wait(50);
    assert!(remote_y().is_some_and(|y| y < 600.0));
}

#[test]
fn the_web_remote_is_hosted_only_once_downloaded_and_can_be_fetched_and_deleted() {
    let ui = open(2000.0);
    let settings = ui.global::<ui::NetworkSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_fetch_web(move || note.borrow_mut().push("fetch".to_owned()));
    let note = heard.clone();
    settings.on_delete_web(move || note.borrow_mut().push("delete".to_owned()));
    let note = heard.clone();
    settings.on_set_host_web(move |on| note.borrow_mut().push(format!("host {on}")));
    ui.show().expect("shows");
    wait(50);
    let host = || {
        control(
            &ui,
            "WebRemoteOptions",
            AccessibleRole::Checkbox,
            "Host Web Remote",
        )
    };
    let buttons = || {
        section(&ui, "WebRemoteOptions")
            .query_descendants()
            .match_accessible_role(AccessibleRole::Button)
            .find_all()
    };
    let check_on_launch = || {
        control(
            &ui,
            "WebRemoteOptions",
            AccessibleRole::Checkbox,
            "Check for updates on launch",
        )
    };
    assert_eq!(host().accessible_enabled(), Some(false));
    assert_eq!(check_on_launch().accessible_enabled(), Some(false));
    assert_eq!(buttons().len(), 1, "only a way to download it");
    buttons()[0].invoke_accessible_default_action();

    settings.set_web_version("0.1.0".into());
    wait(20);
    assert_eq!(host().accessible_enabled(), Some(true));
    assert_eq!(check_on_launch().accessible_enabled(), Some(true));
    host().invoke_accessible_default_action();
    let [fetch, delete] = buttons().try_into().ok().expect("check and delete");
    fetch.invoke_accessible_default_action();
    delete.invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), ["fetch", "host true", "fetch", "delete"]);

    settings.set_web_busy(true);
    wait(20);
    assert!(
        buttons()
            .iter()
            .all(|button| button.accessible_enabled() == Some(false))
    );
}

#[test]
fn the_password_is_asked_for_only_when_required_and_new_devices_are_allowed() {
    let ui = open(2000.0);
    let settings = ui.global::<ui::NetworkSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    settings.on_set_require_password(move |on| note.borrow_mut().push(on));
    ui.show().expect("shows");
    wait(50);
    let require = || {
        control(
            &ui,
            "RemoteOptions",
            AccessibleRole::Checkbox,
            "Require password for new devices",
        )
    };
    // The devices' names are the only fields while the password is hidden.
    let fields = || {
        section(&ui, "RemoteOptions")
            .query_descendants()
            .match_accessible_role(AccessibleRole::TextInput)
            .find_all()
            .len()
    };
    assert_eq!(require().accessible_enabled(), Some(false));
    assert_eq!(fields(), 0);

    settings.set_allow_new(true);
    wait(20);
    assert_eq!(require().accessible_enabled(), Some(true));
    require().invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), [true]);
    assert_eq!(fields(), 1, "the password");
}
