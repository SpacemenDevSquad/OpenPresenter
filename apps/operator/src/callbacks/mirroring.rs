//! Settings → Connections → Mirroring, Connection → Mirror OpenPresenter
//! Instance…, and the toasts saying who connected (ADR-0024).

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let settings = ui.global::<ui::MirroringSettings>();
    settings.on_shown(|| with_controller(|c| c.show_mirroring_settings()));
    settings.on_set_allowed(|on| with_controller(|c| c.set_mirroring_allowed(on)));
    settings.on_set_allow_new(|on| with_controller(|c| c.set_allow_new_mirrors(on)));
    settings.on_set_require_password(|on| with_controller(|c| c.set_require_mirror_password(on)));
    settings.on_set_live_control(|on| with_controller(|c| c.set_mirrors_control_live(on)));
    settings.on_set_password(|text| with_controller(|c| c.set_mirror_password_text(&text)));
    settings.on_set_your_name(|text| with_controller(|c| c.set_person_name(&text)));
    settings.on_set_your_color(|color| with_controller(|c| c.set_person_color(color)));
    settings.on_remove_device(|index| {
        if let Ok(index) = usize::try_from(index) {
            with_controller(|c| c.remove_mirror(index));
        }
    });
    settings.on_stop_pairing(|connection| {
        if let Ok(connection) = u64::try_from(connection) {
            with_controller(|c| c.stop_mirror_pairing(connection));
        }
    });

    let mirroring = ui.global::<ui::Mirroring>();
    mirroring.on_open_dialog(|| with_controller(|c| c.open_mirror_dialog()));
    mirroring.on_connect(|host, port| with_controller(|c| c.connect_to_master(&host, &port)));
    mirroring.on_pair(|password| with_controller(|c| c.pair_with_master(&password)));
    mirroring.on_cancel(|| with_controller(|c| c.cancel_mirror_dialog()));
    mirroring.on_stop(|| with_controller(|c| c.stop_mirroring()));

    ui.global::<ui::Toasts>()
        .on_dismiss(|id| with_controller(|c| c.dismiss_toast(id)));
}
