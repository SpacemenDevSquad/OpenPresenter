//! Settings → Media: the sidebar jumps to it, and each folder has its own
//! Open and Purge buttons.

use super::support::{click_at, click_named, wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_sidebar_jumps_to_media_and_each_folder_has_its_buttons() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    let media = ui.global::<ui::MediaSettings>();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hear = |name: &'static str| {
        let heard = heard.clone();
        move || heard.borrow_mut().push(name)
    };
    media.on_open_images(hear("open images"));
    media.on_purge_images(hear("purge images"));
    media.on_open_videos(hear("open videos"));
    media.on_purge_videos(hear("purge videos"));
    media.on_open_sounds(hear("open sounds"));
    media.on_purge_sounds(hear("purge sounds"));
    media.on_open_fonts(hear("open fonts"));
    media.on_purge_fonts(hear("purge fonts"));
    ui.show().expect("shows");
    // Images, Video and Fonts are one section now: Configuration's fifth
    // link is Media (the Hotkeys page's links follow its nine).
    let links: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "SidebarLink").collect();
    assert_eq!(links.len(), 12);
    let link = &links[4];
    let inside = |label: &ElementHandle| {
        let (corner, size) = (link.absolute_position(), link.size());
        let y = label.absolute_position().y;
        label.absolute_position().x < 300.0 && y >= corner.y && y < corner.y + size.height
    };
    assert!(ElementHandle::find_by_accessible_label(&ui, "Media").any(|label| inside(&label)));
    let (corner, size) = (link.absolute_position(), link.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 10.0, corner.y + size.height / 2.0),
        200,
    );
    wait(100);
    let section = ElementHandle::find_by_element_type_name(&ui, "MediaOptions")
        .next()
        .expect("the Media section");
    // Its top is just under the tab bar.
    let top = section.absolute_position().y;
    assert!((90.0..150.0).contains(&top), "jumped to the top: {top}");
    for name in ["Images", "Videos", "Sounds", "Fonts"] {
        click_named(&ui, &format!("Open {name} Folder"));
        click_named(&ui, &format!("Purge {name}…"));
        wait(100);
    }
    assert_eq!(
        *heard.borrow(),
        [
            "open images",
            "purge images",
            "open videos",
            "purge videos",
            "open sounds",
            "purge sounds",
            "open fonts",
            "purge fonts",
        ]
    );
}

#[test]
fn the_folder_buttons_are_one_width_and_line_up() {
    let ui = window(1400.0, 900.0);
    ui.global::<ui::Navigation>().set_current_tab(3);
    ui.global::<ui::Navigation>().invoke_jump_to_settings(4);
    ui.show().expect("shows");
    wait(100);
    let buttons: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "FolderButton")
        .map(|button| (button.absolute_position(), button.size()))
        .collect();
    // Open and Purge for five folders, then Get a Key… and Download
    // Translation….
    assert_eq!(buttons.len(), 12);
    let width = buttons[0].1.width;
    assert!(buttons.iter().all(|(_, size)| size.width == width));
    // Every Open button starts at one place, and every Purge button too.
    let (folders, rest) = buttons.split_at(10);
    for column in [0, 1] {
        let x = folders[column].0.x;
        for (corner, _) in folders.iter().skip(column).step_by(2) {
            assert_eq!(corner.x, x);
        }
    }
    // Get a Key… lines up under the Purge buttons, Download Translation…
    // under the Open ones.
    assert_eq!(rest[0].0.x, folders[1].0.x);
    assert_eq!(rest[1].0.x, folders[0].0.x);
}
