//! How wide the sidebars are (ADR-0020), kept between runs.

use super::Controller;
use crate::ui::Sidebars;
use slint::ComponentHandle;

/// Settings: each sidebar's width, in points.
const SHOW_LEFT_SETTING: &str = "sidebars.show_left";
const SHOW_RIGHT_SETTING: &str = "sidebars.show_right";
const EDIT_LEFT_SETTING: &str = "sidebars.edit_left";
const EDIT_RIGHT_SETTING: &str = "sidebars.edit_right";

impl Controller {
    /// Gives the window the widths of last time. Those never dragged keep
    /// the window's own.
    pub(super) fn restore_sidebars(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let saved = |key| -> Option<f32> {
            let width: f32 = database.setting(key).ok().flatten()?.parse().ok()?;
            // The window keeps it within what fits.
            (width.is_finite() && width > 0.0).then_some(width)
        };
        let sidebars = ui.global::<Sidebars>();
        if let Some(width) = saved(SHOW_LEFT_SETTING) {
            sidebars.set_show_left(width);
        }
        if let Some(width) = saved(SHOW_RIGHT_SETTING) {
            sidebars.set_show_right(width);
        }
        if let Some(width) = saved(EDIT_LEFT_SETTING) {
            sidebars.set_edit_left(width);
        }
        if let Some(width) = saved(EDIT_RIGHT_SETTING) {
            sidebars.set_edit_right(width);
        }
    }

    /// A sidebar was dragged to a new width and let go.
    pub fn sidebars_changed(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let sidebars = ui.global::<Sidebars>();
        for (key, width) in [
            (SHOW_LEFT_SETTING, sidebars.get_show_left()),
            (SHOW_RIGHT_SETTING, sidebars.get_show_right()),
            (EDIT_LEFT_SETTING, sidebars.get_edit_left()),
            (EDIT_RIGHT_SETTING, sidebars.get_edit_right()),
        ] {
            if let Err(error) = database.set_setting(key, &width.round().to_string()) {
                tracing::warn!(%error, "couldn't save a sidebar's width");
            }
        }
    }
}
