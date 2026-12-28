//! Settings' search bar: what it finds, and going to it.

use super::support::{wait, window};
use crate::commands::list::COMMANDS;
use crate::settings_search::{entries::entries, go_to, matches, show_results};
use crate::ui::{self, CommandRow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

/// The window on Settings, with the commands listed as the controller
/// would list them.
fn settings_window() -> ui::AppWindow {
    let ui = window(1400.0, 800.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    let rows: Vec<CommandRow> = COMMANDS
        .iter()
        .map(|command| CommandRow {
            name: command.name.into(),
            ..Default::default()
        })
        .collect();
    ui.global::<ui::Commands>()
        .set_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.show().expect("shows");
    wait(50);
    ui
}

#[test]
fn every_setting_found_is_there_and_shown_highlighted() {
    let ui = settings_window();
    let search = ui.global::<ui::SettingsSearch>();
    for entry in entries() {
        // The entry's own name finds it, somewhere in the results.
        let index = matches(&entry.name)
            .iter()
            .position(|found| found.id == entry.id)
            .unwrap_or_else(|| panic!("{} isn't found by its name", entry.name));
        go_to(&ui, &entry.name, index as i32);
        // The window draws the page that opened before the setting is
        // scrolled to, as it would within a frame.
        wait(10);
        let _ = ElementHandle::find_by_element_type_name(&ui, "Findable").count();
        wait(100);
        assert_eq!(search.get_found(), entry.id.as_str());
        let findable = ElementHandle::find_by_accessible_label(&ui, &entry.id)
            .find(|element| element.accessible_role() == Some(AccessibleRole::Groupbox))
            .unwrap_or_else(|| panic!("{} isn't shown", entry.id));
        // Scrolled into the page's view.
        let top = findable.absolute_position().y;
        assert!(
            (0.0..800.0).contains(&top),
            "{} is at {top}, out of view",
            entry.id
        );
    }
}

#[test]
fn the_highlight_goes_after_a_moment() {
    let ui = settings_window();
    go_to(&ui, "allow mirroring", 0);
    wait(100);
    let search = ui.global::<ui::SettingsSearch>();
    assert_eq!(search.get_found(), "mirroring.allow");
    wait(2000);
    assert_eq!(search.get_found(), "");
}

#[test]
fn typing_lists_results_and_clicking_one_goes_there() {
    let ui = settings_window();
    let search = ui.global::<ui::SettingsSearch>();
    let weak = ui.as_weak();
    search.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            show_results(&ui, &query);
        }
    });
    let weak = ui.as_weak();
    search.on_choose(move |index| {
        if let Some(ui) = weak.upgrade() {
            let query = ui.global::<ui::SettingsSearch>().get_query();
            go_to(&ui, &query, index);
        }
    });
    let field = ElementHandle::find_by_element_type_name(&ui, "TextField")
        .find(|element| element.accessible_placeholder_text().as_deref() == Some("Search settings"))
        .expect("the search bar");
    field.set_accessible_value("frame times");
    wait(50);
    let result = ElementHandle::find_by_accessible_label(&ui, "Show frame times on the displays")
        .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .expect("the result");
    result.invoke_accessible_default_action();
    wait(100);
    assert_eq!(search.get_found(), "developer.frame-times");
    assert_eq!(ui.global::<ui::Navigation>().get_settings_page(), 1);
}
