//! Settings → Maintenance: the sidebar jumps to it, and it offers to
//! uninstall OpenPresenter.

use super::support::{click_at, click_named, wait, window};
use crate::ui;
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, LogicalPosition};
use std::cell::Cell;
use std::rc::Rc;

const HEIGHT: f32 = 900.0;

#[test]
fn the_sidebar_jumps_to_maintenance_and_it_offers_uninstalling() {
    let ui = window(1400.0, HEIGHT);
    ui.global::<ui::Navigation>().set_current_tab(3);
    let asked = Rc::new(Cell::new(0));
    let ask = asked.clone();
    ui.global::<ui::MaintenanceSettings>()
        .on_uninstall(move || ask.set(ask.get() + 1));
    ui.show().expect("shows");
    wait(50);
    let top = || {
        ElementHandle::find_by_element_type_name(&ui, "MaintenanceOptions")
            .next()
            .expect("the Maintenance section")
            .absolute_position()
            .y
    };
    // The sidebar link with "Maintenance" in it.
    let link = ElementHandle::find_by_element_type_name(&ui, "SidebarLink")
        .find(|link| {
            let (corner, size) = (link.absolute_position(), link.size());
            ElementHandle::find_by_accessible_label(&ui, "Maintenance").any(|label| {
                let at = label.absolute_position();
                at.x >= corner.x
                    && at.x < corner.x + size.width
                    && at.y >= corner.y
                    && at.y < corner.y + size.height
            })
        })
        .expect("the Maintenance link");
    let (corner, size) = (link.absolute_position(), link.size());
    click_at(
        ui.window(),
        LogicalPosition::new(corner.x + 10.0, corner.y + size.height / 2.0),
        200,
    );
    wait(100);
    // The last section: the page scrolls to its end, which brings it up
    // from far below the window.
    assert!(top() < HEIGHT / 2.0, "in sight after the jump: {}", top());
    click_named(&ui, "Uninstall OpenPresenter…");
    wait(50);
    assert_eq!(asked.get(), 1);
}
