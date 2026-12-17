//! The gradients of elements, in the color pop-out.

use crate::controller::ColorTarget;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let looks = ui.global::<ui::Looks>();
    looks.on_set_gradient(|target, on| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_gradient(target, on));
        }
    });
    looks.on_set_gradient_color(|target, color| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_gradient_color(target, color));
        }
    });
    looks.on_set_gradient_hex(|target, hex| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_gradient_hex(target, &hex));
        }
    });
    looks.on_set_gradient_angle(|target, text| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_gradient_angle(target, &text));
        }
    });
}
