//! Settings → Deck → Custom aspect ratios (ADR-0005): typed, or from a
//! display, listed in a box like the timers', and offered by the Aspect
//! ratio menus.

use super::support::{wait, window};
use crate::ui::{self, CustomSize, SlideSizes};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn custom_aspect_ratios_are_added_listed_and_deleted() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let sizes = ui.global::<SlideSizes>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let note = heard.clone();
    sizes.on_add_typed(move |text| note.borrow_mut().push(format!("typed {text}")));
    let note = heard.clone();
    sizes.on_add_display(move |index| note.borrow_mut().push(format!("display {index}")));
    let note = heard.clone();
    sizes.on_delete(move |index| note.borrow_mut().push(format!("delete {index}")));
    let displays: Vec<SharedString> = vec!["Front (1920×1080)".into()];
    sizes.set_displays(Rc::new(VecModel::from(displays)).into());
    ui.show().expect("shows");
    wait(50);
    let section = || {
        ElementHandle::find_by_element_type_name(&ui, "CustomSizeOptions")
            .next()
            .expect("the section")
    };
    let button = |label: &'static str| {
        section()
            .query_descendants()
            .match_predicate(move |element| {
                element.accessible_role() == Some(AccessibleRole::Button)
                    && element.accessible_label().as_deref() == Some(label)
            })
            .find_first()
            .unwrap_or_else(|| panic!("the {label} button"))
    };
    // Nothing typed and no display chosen: nothing to add.
    assert_eq!(button("Add").accessible_enabled(), Some(false));
    assert_eq!(button("Add from display").accessible_enabled(), Some(false));
    let field = section()
        .query_descendants()
        .match_predicate(|element| element.accessible_role() == Some(AccessibleRole::TextInput))
        .find_first()
        .expect("the field");
    field.set_accessible_value("16:8");
    wait(20);
    button("Add").invoke_accessible_default_action();
    wait(20);
    assert_eq!(field.accessible_value().as_deref(), Some(""), "cleared");
    // The list: name, size and a bin.
    let custom = vec![CustomSize {
        name: "16:8".into(),
        details: "2160×1080".into(),
    }];
    sizes.set_custom(Rc::new(VecModel::from(custom)).into());
    wait(50);
    assert!(ElementHandle::find_by_accessible_label(&ui, "2160×1080").count() > 0);
    button("Delete").invoke_accessible_default_action();
    assert_eq!(*heard.borrow(), ["typed 16:8", "delete 0"]);
    // The box stays its size with many.
    let height = section().size().height;
    let many: Vec<CustomSize> = (0..30)
        .map(|index| CustomSize {
            name: format!("{index}:1").into(),
            details: String::new().into(),
        })
        .collect();
    sizes.set_custom(Rc::new(VecModel::from(many)).into());
    wait(50);
    assert_eq!(section().size().height, height);
}

#[test]
fn the_aspect_ratio_menus_offer_the_custom_sizes() {
    let ui = window(1400.0, 3000.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().set_settings_page(1);
    let names: Vec<SharedString> = vec!["16:9".into(), "16:10".into(), "4:3".into(), "16:8".into()];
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
        .match_predicate(|element| element.accessible_label().as_deref() == Some("16:8"))
        .find_first();
    assert!(shown.is_some(), "the Aspect ratio menu shows 16:8");
}
