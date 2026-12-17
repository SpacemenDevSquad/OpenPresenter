//! Gradients (in the color pop-out), what is drawn around letters, and lines.

use super::place;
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
    looks.on_set_arrows(|arrows| with_controller(|c| c.editor_set_arrows(arrows)));
    looks.on_add_line_point(|line, x, y| {
        with_controller(|c| c.editor_add_line_point(place(line), x, y))
    });
    looks.on_move_line_point(|line, point, x, y, steps, free| {
        with_controller(|c| {
            c.editor_move_line_point(place(line), place(point), (x, y), steps, free)
        })
    });
    looks.on_select_line_point(|line, point, toggle| {
        with_controller(|c| c.editor_select_line_point(place(line), place(point), toggle))
    });
    looks.on_unselect_line_points(|| with_controller(|c| c.editor_unselect_line_points()));
    looks.on_set_shadow_on(|on| with_controller(|c| c.editor_set_text_shadow(on)));
}
