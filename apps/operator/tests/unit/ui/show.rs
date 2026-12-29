//! The Show tab: the slide grid, the sidebar's tabs and the props.

use super::support::{click_at, click_named, wait, window};
use crate::ui::{self, ItemData, PlaylistRow, ReflowRow, Sizes, SlideData};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn slides_fill_their_row_with_as_many_as_chosen() {
    let ui = window(1400.0, 900.0);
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
    let ui = window(1400.0, 900.0);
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
        wait(50);
    };
    type_in(0);
    click_named(&ui, "Delete Slide Break");
    assert!(joined.borrow().is_empty(), "nothing before the first slide");
    type_in(1);
    click_named(&ui, "Delete Slide Break");
    assert_eq!(*joined.borrow(), [1]);
}

#[test]
fn renaming_types_over_the_name_in_its_place() {
    let ui = window(1400.0, 900.0);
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
        wait(50);
        for text in keys {
            for event in [
                WindowEvent::KeyPressed { text: text.clone() },
                WindowEvent::KeyReleased { text: text.clone() },
            ] {
                ui.window().dispatch_event(event);
            }
        }
        wait(50);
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
    let ui = window(1400.0, 900.0);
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
        click_at(ui.window(), LogicalPosition::new(x, y), 30);
    };
    playlist.invoke_pick_divider_color(0, 400.0, 200.0);
    wait(50);
    // The square's top left corner is nearly white, its bottom nearly
    // black.
    click(413.0, 213.0);
    click(500.0, 411.0);
    // Beside the picker.
    click(900.0, 700.0);
    assert_eq!(*heard.borrow(), ["open 0", "FEFDFD", "010101", "done"]);
}

#[test]
fn props_are_listed_and_clicked_as_a_list_or_a_grid() {
    let ui = window(1400.0, 900.0);
    let props = ui.global::<crate::ui::Props>();
    let opened = Rc::new(RefCell::new(0));
    let heard = opened.clone();
    props.on_opened(move || *heard.borrow_mut() += 1);
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let heard = clicked.clone();
    props.on_clicked(move |index| heard.borrow_mut().push(index));
    ui.show().expect("shows");
    click_named(&ui, "Props");
    wait(50);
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
fn the_live_video_can_be_paused_and_moved() {
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::PointerEventButton;
    let ui = window(1400.0, 900.0);
    let live_media = ui.global::<ui::LiveMedia>();
    live_media.set_shown(true);
    live_media.set_duration(60_000.0);
    live_media.set_position(15_000.0);
    let pressed = Rc::new(RefCell::new(0));
    let counted = pressed.clone();
    live_media.on_play_pause(move || *counted.borrow_mut() += 1);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let started = heard.clone();
    live_media.on_scrub_started(move || started.borrow_mut().push("start".to_string()));
    let moved = heard.clone();
    live_media.on_scrubbed(move |at| {
        moved
            .borrow_mut()
            .push(format!("to {}", (at / 1000.0).round()))
    });
    let ended = heard.clone();
    live_media.on_scrub_ended(move |at| {
        ended
            .borrow_mut()
            .push(format!("end {}", (at / 1000.0).round()))
    });
    ui.show().expect("shows");
    wait(10);

    click_named(&ui, "Pause");
    assert_eq!(*pressed.borrow(), 1);

    // Dragging moves it as the mouse goes: live on the output.
    let bar = ElementHandle::find_by_element_id(&ui, "LiveMediaBar::bar")
        .next()
        .expect("the bar");
    let (corner, size) = (bar.absolute_position(), bar.size());
    let at = |part: f32| {
        LogicalPosition::new(corner.x + size.width * part, corner.y + size.height / 2.0)
    };
    let button = PointerEventButton::Left;
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position: at(0.25) });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(0.25),
        button,
    });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(0.75) });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(0.75),
        button,
    });
    assert_eq!(*heard.borrow(), ["start", "to 15", "to 45", "end 45"]);
}

#[test]
fn the_empty_grid_text_stays_inside_the_grid_in_the_smallest_window() {
    use i_slint_backend_testing::ElementHandle;
    let ui = window(820.0, 520.0);
    ui.global::<ui::Library>().set_open(true);
    ui.show().expect("shows");
    let grid = ElementHandle::find_by_element_type_name(&ui, "SlideGrid")
        .next()
        .expect("the grid");
    let text = ElementHandle::find_by_accessible_label(
        &ui,
        "No slides yet.\nClick a deck in the library to add it,\nor use File → Open… to open a presentation (.opp).",
    )
    .next()
    .expect("the text");
    let (grid_x, grid_width) = (grid.absolute_position().x, grid.size().width);
    let (text_x, text_width) = (text.absolute_position().x, text.size().width);
    assert!(
        text_x >= grid_x,
        "{text_x} starts left of the grid at {grid_x}"
    );
    assert!(
        text_x + text_width <= grid_x + grid_width,
        "{} ends right of the grid at {}",
        text_x + text_width,
        grid_x + grid_width
    );
}

#[test]
fn slides_with_actions_show_the_macros_symbol_in_the_corner() {
    use i_slint_backend_testing::ElementHandle;
    let ui = window(1400.0, 900.0);
    let slides: Vec<_> = (0..3)
        .map(|index| SlideData {
            index,
            has_actions: index != 1,
            ..Default::default()
        })
        .collect();
    let item = ItemData {
        slides: Rc::new(VecModel::from(slides)).into(),
        ..Default::default()
    };
    let show = ui.global::<ui::Show>();
    show.set_items(Rc::new(VecModel::from(vec![item])).into());
    show.set_live_slide(0);
    ui.show().expect("shows");
    wait(50);
    let cards: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "SlideCard").collect();
    let symbols: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Slide actions").collect();
    assert_eq!(symbols.len(), 2, "only slides with actions");
    let right_edge = |element: &ElementHandle| element.absolute_position().x + element.size().width;
    for (card, symbol) in [(&cards[0], &symbols[0]), (&cards[2], &symbols[1])] {
        assert!(
            right_edge(card) - right_edge(symbol) < 10.0,
            "in the right corner"
        );
        assert!(
            symbol.absolute_position().y - card.absolute_position().y < 10.0,
            "at the top"
        );
    }
    let live = ElementHandle::find_by_element_type_name(&ui, "Text")
        .find(|text| text.accessible_label().as_deref() == Some("LIVE"))
        .expect("the LIVE badge");
    assert!(
        right_edge(&live) <= symbols[0].absolute_position().x,
        "LIVE beside it"
    );
}
