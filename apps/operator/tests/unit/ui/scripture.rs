//! Bible translations: Settings → Media's Scripture controls, the Download
//! Translation box, and the downloads bar beside the converting one.

use super::support::{click_named, wait, window};
use crate::ui;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn media_has_the_scripture_folder_the_key_and_a_download_button() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_settings(4);
    let media = ui.global::<ui::MediaSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hear = |name: &'static str| {
        let heard = heard.clone();
        move || heard.borrow_mut().push(name)
    };
    media.on_open_scripture(hear("open"));
    media.on_purge_scripture(hear("purge"));
    media.on_get_youversion_key(hear("get a key"));
    media.on_download_translation(hear("download"));
    ui.show().expect("shows");
    wait(100);
    click_named(&ui, "Open Scripture Folder");
    click_named(&ui, "Purge Scripture…");
    click_named(&ui, "Get a Key…");
    click_named(&ui, "Download Translation…");
    assert_eq!(*heard.borrow(), ["open", "purge", "get a key", "download"]);
    // The key field shows the saved key, and what is typed goes back.
    media.set_youversion_key("saved".into());
    let fields: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "TextField")
        .filter(|field| field.accessible_placeholder_text().as_deref() == Some("None"))
        .collect();
    let [field] = fields.as_slice() else {
        panic!("one key field, found {}", fields.len());
    };
    assert_eq!(field.accessible_value().as_deref(), Some("saved"));
    field.set_accessible_value("typed");
    assert_eq!(media.get_youversion_key(), "typed");
}

#[test]
fn the_box_switches_between_the_free_bible_api_and_youversion() {
    let ui = window(1400.0, 900.0);
    let dialog = ui.global::<ui::TranslationDialog>();
    let sources = Rc::new(RefCell::new(Vec::new()));
    dialog.on_source_chosen({
        let sources = sources.clone();
        move |source| sources.borrow_mut().push(source)
    });
    dialog.set_rows(ModelRc::new(VecModel::from(vec![row(
        "Made-up Bible",
        true,
    )])));
    dialog.set_open(true);
    ui.show().expect("shows");
    wait(100);
    let said = |text: &str| {
        ElementHandle::find_by_accessible_label(&ui, text)
            .next()
            .is_some()
    };
    assert!(said("Downloaded from the Free Bible API, to use offline."));
    assert!(said("Downloaded"));
    click_named(&ui, "YouVersion");
    click_named(&ui, "Free Bible API");
    assert_eq!(*sources.borrow(), [1, 0]);
    // YouVersion's are added, not downloaded; and without a key, the
    // middle says so.
    dialog.set_source(1);
    wait(100);
    assert!(said("Internet only: nothing is downloaded."));
    assert!(said("Added"));
    dialog.set_error("No YouVersion API key.\nAdd one in Settings → Media.".into());
    wait(100);
    assert!(said("No YouVersion API key.\nAdd one in Settings → Media."));
}

fn row(name: &str, downloaded: bool) -> ui::TranslationRow {
    ui::TranslationRow {
        name: name.into(),
        detail: "English · TST".into(),
        downloaded,
    }
}

#[test]
fn the_box_lists_translations_searches_and_skips_downloaded_ones() {
    let ui = window(1400.0, 900.0);
    let dialog = ui.global::<ui::TranslationDialog>();
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let searched = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    dialog.on_chosen({
        let chosen = chosen.clone();
        move |index| chosen.borrow_mut().push(index)
    });
    dialog.on_searched({
        let searched = searched.clone();
        move |text| searched.borrow_mut().push(text)
    });
    dialog.set_loading(true);
    dialog.set_open(true);
    ui.show().expect("shows");
    wait(100);
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Loading…")
            .next()
            .is_some()
    );
    let rows = [row("Made-up Bible", true), row("Test Version", false)];
    dialog.set_rows(ModelRc::new(VecModel::from(rows.to_vec())));
    dialog.set_loading(false);
    wait(100);
    let buttons = |name: &str| -> Vec<ElementHandle> {
        ElementHandle::find_by_accessible_label(&ui, name)
            .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
            .collect()
    };
    let downloaded = buttons("Made-up Bible");
    assert_eq!(downloaded[0].accessible_enabled(), Some(false));
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Downloaded")
            .next()
            .is_some()
    );
    // The gray text hugs the row's right edge, inside its padding: it
    // doesn't start halfway along.
    let test_row = &buttons("Test Version")[0];
    let detail = ElementHandle::find_by_accessible_label(&ui, "English · TST")
        .next()
        .expect("the row's language and abbreviation");
    let (row_start, row_width) = (test_row.absolute_position().x, test_row.size().width);
    let detail_start = detail.absolute_position().x;
    let detail_end = detail_start + detail.size().width;
    assert!((row_start + row_width - 12.0 - detail_end).abs() < 1.0);
    assert!(
        detail_start > row_start + row_width * 0.7,
        "starts at {detail_start}"
    );
    click_named(&ui, "Test Version");
    assert_eq!(*chosen.borrow(), [1]);
    let search: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "TextField")
        .filter(|field| field.accessible_placeholder_text().as_deref() == Some("Search"))
        .collect();
    search[0].set_accessible_value("kjv");
    assert_eq!(*searched.borrow(), ["kjv"]);
    dialog.set_rows(ModelRc::default());
    wait(100);
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Nothing found")
            .next()
            .is_some()
    );
}

#[test]
fn downloading_has_its_own_bar_and_no_gap_is_left_for_a_hidden_one() {
    let ui = window(1400.0, 900.0);
    let status = ui.global::<ui::Status>();
    status.set_converting(true);
    status.set_downloading(true);
    ui.show().expect("shows");
    wait(100);
    let bars = || -> Vec<f32> {
        ElementHandle::find_by_element_type_name(&ui, "WorkBar")
            .map(|bar| bar.absolute_position().x)
            .collect()
    };
    let both = bars();
    assert_eq!(both.len(), 2, "a bar each");
    assert!(both[0] < both[1]);
    // Either alone sits where the right one was, next to the dot.
    status.set_converting(false);
    wait(100);
    assert_eq!(bars(), [both[1]]);
    status.set_converting(true);
    status.set_downloading(false);
    wait(100);
    assert_eq!(bars(), [both[1]]);
}
