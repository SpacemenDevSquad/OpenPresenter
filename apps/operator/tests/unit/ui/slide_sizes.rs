//! Settings → Deck → Custom aspect ratios (ADR-0005): made in a dialog,
//! listed in a box like the timers', and offered by the Aspect ratio
//! menus.

use super::support::{wait, window};
use crate::ui::{self, CustomSize, SlideSizes};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn create_new_ratio_opens_a_dialog_for_a_ratio_resolution_or_output() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let sizes = ui.global::<SlideSizes>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    sizes.on_create(move |mode, first, second, output| {
        note.borrow_mut()
            .push(format!("{mode} {first} {second} {output}"));
    });
    let note = heard.clone();
    sizes.on_highlight(move |index| note.borrow_mut().push(format!("ring {index}")));
    let displays: Vec<SharedString> = vec!["Front (1920×1080)".into()];
    sizes.set_displays(Rc::new(VecModel::from(displays)).into());
    ui.show().expect("shows");
    wait(50);
    let button = |label: &'static str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
            .unwrap_or_else(|| panic!("the {label} button"))
    };
    // Only the button and the list: no fields until the dialog opens.
    let fields = || {
        ElementHandle::find_by_element_type_name(&ui, "NewRatioDialog")
            .next()
            .map(|dialog| {
                dialog
                    .query_descendants()
                    .match_predicate(|element| {
                        element.accessible_role() == Some(AccessibleRole::TextInput)
                    })
                    .find_all()
            })
            .unwrap_or_default()
    };
    assert!(fields().is_empty());
    button("Create New Ratio").invoke_accessible_default_action();
    wait(50);
    assert!(sizes.get_dialog_open());
    // Ratio: two numbers, then Create.
    assert_eq!(button("Create").accessible_enabled(), Some(false));
    let typed = fields();
    assert_eq!(typed.len(), 2);
    typed[0].set_accessible_value("16");
    typed[1].set_accessible_value("8");
    wait(20);
    button("Create").invoke_accessible_default_action();
    // Output: a display from the menu.
    button("Output").invoke_accessible_default_action();
    wait(50);
    assert!(fields().is_empty());
    assert_eq!(button("Create").accessible_enabled(), Some(false));
    sizes.set_dialog_output(0);
    wait(20);
    button("Create").invoke_accessible_default_action();
    // Back to Ratio: the output chosen is no longer ringed.
    button("Ratio").invoke_accessible_default_action();
    button("Output").invoke_accessible_default_action();
    assert_eq!(
        *heard.borrow(),
        ["0 16 8 -1", "ring -1", "2 16 8 0", "ring -1", "ring 0"]
    );
    heard.borrow_mut().clear();
    // What is wrong shows in the dialog; Cancel closes it.
    sizes.set_dialog_error("Same as 16:9".into());
    wait(20);
    assert!(ElementHandle::find_by_accessible_label(&ui, "Same as 16:9").count() > 0);
    button("Cancel").invoke_accessible_default_action();
    assert!(!sizes.get_dialog_open());
    assert_eq!(*heard.borrow(), ["ring -1"], "Cancel takes the ring away");
}

#[test]
fn custom_aspect_ratios_are_listed_with_lines_between_and_deleted() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let sizes = ui.global::<SlideSizes>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    sizes.on_delete(move |index| note.borrow_mut().push(format!("delete {index}")));
    let rows = |count: usize| -> slint::ModelRc<CustomSize> {
        let rows: Vec<CustomSize> = (0..count)
            .map(|index| CustomSize {
                name: format!("{}:1", index + 2).into(),
                details: format!("{}×1080", (index + 2) * 1080).into(),
            })
            .collect();
        Rc::new(VecModel::from(rows)).into()
    };
    sizes.set_custom(rows(3));
    ui.show().expect("shows");
    wait(50);
    let section = || {
        ElementHandle::find_by_element_type_name(&ui, "CustomSizeOptions")
            .next()
            .expect("the section")
    };
    assert!(ElementHandle::find_by_accessible_label(&ui, "2:1").count() > 0);
    assert!(ElementHandle::find_by_accessible_label(&ui, "2160×1080").count() > 0);
    // A thin line between each two rows, none above the first.
    let lines = section()
        .query_descendants()
        .match_predicate(|element| element.size().height == 1.0 && element.size().width > 300.0)
        .find_all();
    assert_eq!(lines.len(), 2);
    let bin = section()
        .query_descendants()
        .match_predicate(|element| element.accessible_label().as_deref() == Some("Delete"))
        .find_first()
        .expect("a bin");
    bin.invoke_accessible_default_action();
    assert_eq!(*heard.borrow(), ["delete 0"]);
    // The box stays its size with many.
    let height = section().size().height;
    sizes.set_custom(rows(30));
    wait(50);
    assert_eq!(section().size().height, height);
}

#[test]
fn the_aspect_ratio_menus_offer_the_custom_sizes() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let names: Vec<SharedString> = vec!["16:9".into(), "16:10".into(), "4:3".into(), "2:1".into()];
    ui.global::<SlideSizes>()
        .set_names(Rc::new(VecModel::from(names)).into());
    ui.global::<ui::DeckSettings>().set_size_index(3);
    ui.show().expect("shows");
    wait(50);
    // Settings → Deck's menu shows the custom one chosen.
    let deck = ElementHandle::find_by_element_type_name(&ui, "DeckOptions")
        .next()
        .expect("the Deck section");
    let shown = deck
        .query_descendants()
        .match_predicate(|element| element.accessible_label().as_deref() == Some("2:1"))
        .find_first();
    assert!(shown.is_some(), "the Aspect ratio menu shows 2:1");
    // The custom ones come after every default for new decks.
    let below = |label: &'static str| {
        deck.query_descendants()
            .match_predicate(move |element| element.accessible_label().as_deref() == Some(label))
            .find_first()
            .map(|element| element.absolute_position().y)
            .unwrap_or_else(|| panic!("{label}"))
    };
    let custom = ElementHandle::find_by_element_type_name(&ui, "CustomSizeOptions")
        .next()
        .expect("the custom ratios")
        .absolute_position()
        .y;
    assert!(custom > below("Transition"), "below the transition");
    assert!(custom < below("Text imports"), "above the imports");
}

#[test]
fn pointing_at_an_output_in_the_list_rings_it() {
    use slint::LogicalPosition;
    use slint::platform::WindowEvent;
    let ui = window(1400.0, 900.0);
    let sizes = ui.global::<SlideSizes>();
    let rung = Rc::new(RefCell::new(Vec::new()));
    let note = rung.clone();
    sizes.on_highlight(move |index| note.borrow_mut().push(index));
    let displays: Vec<SharedString> = vec!["Front (1920×1080)".into(), "Back (1280×720)".into()];
    sizes.set_displays(Rc::new(VecModel::from(displays)).into());
    sizes.set_dialog_mode(2);
    sizes.set_dialog_open(true);
    ui.show().expect("shows");
    wait(50);
    let menu = ElementHandle::find_by_element_type_name(&ui, "NewRatioDialog")
        .next()
        .expect("the dialog")
        .query_descendants()
        .match_predicate(|element| element.accessible_role() == Some(AccessibleRole::Combobox))
        .find_first()
        .expect("the Output list");
    let (corner, size) = (menu.absolute_position(), menu.size());
    super::support::click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 20.0, corner.y + size.height / 2.0),
        20,
    );
    // The list opens under it: 4 px below, 6 px padding, 28 px rows.
    let row = |index: f32| {
        LogicalPosition::new(
            corner.x + 30.0,
            corner.y + size.height + 4.0 + 6.0 + 14.0 + index * 28.0,
        )
    };
    for position in [row(1.0), row(0.0)] {
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        wait(20);
    }
    let rung = rung.borrow();
    assert!(rung.contains(&1), "Back was rung: {rung:?}");
    assert_eq!(rung.last(), Some(&0), "then Front: {rung:?}");
}
