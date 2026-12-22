//! Config → Content: a timer's and the time's settings show only for
//! them, and the overtime color only for a timer that keeps counting; the
//! time zone menu searches.

use super::support::{click_at, wait, window};
use crate::ui::{self, Editor, ElementConfig};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn timer_and_time_settings_show_only_when_chosen() {
    let ui = window(1400.0, 2000.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_toolbar_tab(1);
    editor.set_current_slide(0);
    editor.set_selected_kind(0);
    editor.set_selected_count(1);
    let config = ui.global::<ElementConfig>();
    config.set_shown(true);
    config.set_source_shown(true);
    ui.show().expect("shows");
    let height = || {
        ElementHandle::find_by_element_type_name(&ui, "ConfigSection")
            .next()
            .expect("the Config section")
            .size()
            .height
    };
    let label = |text: &str| ElementHandle::find_by_accessible_label(&ui, text).count();
    config.set_source(0);
    wait(50);
    let standard = height();
    assert_eq!(label("Show seconds"), 0);
    // A timer: its menu; the overtime box only if it keeps counting.
    config.set_source(4);
    wait(50);
    let timer = height();
    assert!(timer > standard + 20.0, "{timer} after {standard}");
    assert_eq!(label("Overtime color"), 0);
    config.set_overtime_shown(true);
    wait(50);
    assert!(label("Overtime color") > 0);
    config.set_overtime_on(true);
    wait(50);
    assert!(height() > timer + 40.0, "the box and its color");
    // The time: zone, format and seconds.
    config.set_source(5);
    wait(50);
    assert!(label("Show seconds") > 0);
    assert_eq!(label("Overtime color"), 0);
    assert!(height() > timer + 40.0);
}

#[test]
fn the_time_zone_menu_searches_and_chooses_from_what_it_found() {
    let ui = window(1400.0, 2000.0);
    ui.global::<ui::Navigation>().set_current_tab(1);
    let editor = ui.global::<Editor>();
    editor.set_toolbar_tab(1);
    editor.set_current_slide(0);
    editor.set_selected_kind(0);
    editor.set_selected_count(1);
    let config = ui.global::<ElementConfig>();
    config.set_shown(true);
    config.set_source_shown(true);
    config.set_source(5);
    let zones: Vec<SharedString> = vec![
        "Computer".into(),
        "Asia/Tokyo".into(),
        "Europe/Paris".into(),
    ];
    config.set_zones(Rc::new(VecModel::from(zones)).into());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    config.on_search_zones(move |query| note.borrow_mut().push(format!("search {query}")));
    let note = heard.clone();
    config.on_set_zone(move |place| note.borrow_mut().push(format!("zone {place}")));
    ui.show().expect("shows");
    wait(50);
    let middle = |element: &ElementHandle| {
        let (corner, size) = (element.absolute_position(), element.size());
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
    };
    let picker = ElementHandle::find_by_element_type_name(&ui, "ZonePicker")
        .next()
        .expect("the time zone menu");
    click_at(ui.window(), middle(&picker), 20);
    // Opening it shows every zone again; typing searches.
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "p".into() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text: "p".into() });
    wait(20);
    // What Rust found: Paris alone.
    config.set_zone_matches(Rc::new(VecModel::from(vec![2])).into());
    wait(50);
    let paris = ElementHandle::find_by_accessible_label(&ui, "Europe/Paris")
        .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .expect("Paris in the list");
    paris.invoke_accessible_default_action();
    wait(20);
    assert_eq!(*heard.borrow(), ["search ", "search p", "zone 2"]);
    assert_eq!(config.get_zone(), 2);
}
