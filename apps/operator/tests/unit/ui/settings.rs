//! The Settings tab.

use super::support::{click_at, wait, window};
use crate::ui::{self};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition};

#[test]
fn the_settings_sidebar_scrolls_in_a_low_window() {
    let ui = window(820.0, 520.0);
    let navigation = ui.global::<ui::Navigation>();
    navigation.set_current_tab(3);
    ui.show().expect("shows");
    let last = || {
        let entry =
            i_slint_backend_testing::ElementHandle::find_by_element_type_name(&ui, "SidebarEntry")
                .last()
                .expect("an entry");
        (entry.absolute_position(), entry.size())
    };
    let position = LogicalPosition::new(100.0, 400.0);
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -500.0,
    });
    wait(500);
    let (corner, size) = last();
    assert!(corner.y + size.height < 520.0, "Credits is in view");
    let position = LogicalPosition::new(corner.x + 20.0, corner.y + size.height / 2.0);
    click_at(ui.window(), position, 200);
    assert_eq!(navigation.get_settings_page(), 3);
}
