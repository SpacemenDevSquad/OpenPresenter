//! Settings → Connections → Networking and Remote Control (ADR-0023).

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let settings = ui.global::<ui::NetworkSettings>();
    settings.on_shown(|| {
        with_controller(|c| {
            c.show_network_settings();
            c.show_remote_settings();
        })
    });
    settings.on_set_listening(|on| with_controller(|c| c.set_networking(on)));
    settings.on_set_port(|text| with_controller(|c| c.set_network_port_text(&text)));
    settings.on_set_remote(|on| with_controller(|c| c.set_remote_control(on)));
    settings.on_set_allow_new(|on| with_controller(|c| c.set_allow_new_devices(on)));
    settings.on_set_password(|text| with_controller(|c| c.set_remote_password_text(&text)));
    settings.on_rename_device(|id, name| {
        with_controller(|c| c.rename_remote_device(i64::from(id), &name))
    });
    settings.on_remove_device(|id| with_controller(|c| c.remove_remote_device(i64::from(id))));
}
