//! Gradients (in the color pop-out), and what is drawn around letters.

use crate::controller::with_controller;
use crate::controller::{ColorTarget, TextNumber};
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
    looks.on_set_text_number(|number, text| {
        if let Some(number) = TextNumber::from_index(number) {
            with_controller(|c| c.editor_set_text_number(number, &text));
        }
    });
    looks.on_step_text_number(|number, step| {
        if let Some(number) = TextNumber::from_index(number) {
            with_controller(|c| c.editor_step_text_number(number, step));
        }
    });
    looks.on_set_shadow_on(|on| with_controller(|c| c.editor_set_text_shadow(on)));
}
