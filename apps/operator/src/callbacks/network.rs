//! Settings → Connections → Networking and Remote Controller (ADR-0023).

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let settings = ui.global::<ui::NetworkSettings>();
    settings.on_shown(|| {
        with_controller(|c| {
            c.show_network_settings();
            c.show_web_remote_settings();
            c.show_remote_settings();
        })
    });
    settings.on_set_listening(|on| with_controller(|c| c.set_networking(on)));
    settings.on_set_port(|text| with_controller(|c| c.set_network_port_text(&text)));
    settings.on_set_host_web(|on| with_controller(|c| c.set_host_web_remote(on)));
    settings.on_fetch_web(|| with_controller(|c| c.fetch_web_remote()));
    settings.on_delete_web(|| with_controller(|c| c.delete_web_remote()));
    settings
        .on_set_check_web_on_launch(|on| with_controller(|c| c.set_check_web_remote_on_launch(on)));
    settings.on_set_web_pre_releases(|on| with_controller(|c| c.set_web_remote_pre_releases(on)));
    settings.on_set_controller(|on| with_controller(|c| c.set_allow_controller(on)));
    settings.on_set_allow_new(|on| with_controller(|c| c.set_allow_new_devices(on)));
    settings.on_set_require_password(|on| with_controller(|c| c.set_require_remote_password(on)));
    settings.on_set_password(|text| with_controller(|c| c.set_remote_password_text(&text)));
    settings.on_rename_device(|id, name| {
        with_controller(|c| c.rename_remote_device(i64::from(id), &name))
    });
    settings.on_remove_device(|id| with_controller(|c| c.remove_remote_device(i64::from(id))));
    settings.on_stop_pairing(|connection| {
        if let Ok(connection) = u64::try_from(connection) {
            with_controller(|c| c.stop_remote_pairing(connection));
        }
    });
}
