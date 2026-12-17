//! Settings → Quick Menu: whether the Show sidebar lists macros, props and
//! timers each as a grid or a list, kept between runs.

use crate::controller::Controller;
use crate::ui::QuickMenu;
use slint::ComponentHandle;

/// A choice: its setting, and how to read and set it in the window.
type Layout = (&'static str, fn(&QuickMenu) -> bool, fn(&QuickMenu, bool));

/// The settings hold "grid" or "list" (the default).
const LAYOUTS: [Layout; 3] = [
    (
        "macros.pinned_layout",
        |menu| menu.get_macros_grid(),
        |menu, grid| menu.set_macros_grid(grid),
    ),
    (
        "props.pinned_layout",
        |menu| menu.get_props_grid(),
        |menu, grid| menu.set_props_grid(grid),
    ),
    (
        "timers.pinned_layout",
        |menu| menu.get_timers_grid(),
        |menu, grid| menu.set_timers_grid(grid),
    ),
];

impl Controller {
    /// Gives the window the choices of last time.
    pub(crate) fn restore_quick_menu(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let menu = ui.global::<QuickMenu>();
        for (key, _, set) in LAYOUTS {
            let saved = database.setting(key).ok().flatten();
            set(&menu, saved.is_some_and(|layout| layout == "grid"));
        }
    }

    /// A grid or a list was chosen.
    pub fn quick_menu_changed(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let menu = ui.global::<QuickMenu>();
        for (key, get, _) in LAYOUTS {
            let layout = if get(&menu) { "grid" } else { "list" };
            if let Err(error) = database.set_setting(key, layout) {
                tracing::warn!(%error, "couldn't save a quick menu layout");
            }
        }
    }
}
