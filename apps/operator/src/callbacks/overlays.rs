//! The quick menu's props.

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let props = ui.global::<ui::Props>();
    props.on_opened(|| with_controller(|c| c.props_opened()));
    props.on_clicked(|index| with_controller(|c| c.prop_clicked(index as usize)));
}
