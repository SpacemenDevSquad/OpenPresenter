//! Showing the blocks, and the choices in their menus.

use crate::controller::Controller;
use crate::controller::macros::canvas::kinds::LAST_KIND;
use crate::controller::macros::canvas::values::{Choice, value_label};
use crate::ui::{MacroBlock, Macros};
use database::DesignKind;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

impl Controller {
    /// The props, screens and timers the blocks' menus offer.
    pub(crate) fn show_macro_choices(&mut self) {
        self.macros.timer_names = self
            .listed_timers()
            .iter()
            .map(|listed| (listed.id, listed.timer.name.clone()))
            .collect();
        self.macros.props = self
            .database()
            .and_then(|database| database.design_names(DesignKind::Prop).ok())
            .unwrap_or_default();
        self.macros.screens = self
            .database()
            .and_then(|database| database.design_names(DesignKind::Screen).ok())
            .unwrap_or_default();
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            let props: Vec<SharedString> = self
                .macros
                .props
                .iter()
                .map(|(_, name)| name.as_str().into())
                .collect();
            macros.set_prop_names(ModelRc::new(VecModel::from(props)));
            let screens: Vec<SharedString> = std::iter::once("Default".into())
                .chain(
                    self.macros
                        .screens
                        .iter()
                        .map(|(_, name)| SharedString::from(name.as_str())),
                )
                .collect();
            macros.set_screen_names(ModelRc::new(VecModel::from(screens)));
            let timers: Vec<SharedString> = self
                .macros
                .timer_names
                .iter()
                .map(|(_, name)| name.as_str().into())
                .collect();
            macros.set_timer_names(ModelRc::new(VecModel::from(timers)));
        }
        self.show_palette_values();
    }

    /// The displays the display blocks offer: those added in Settings →
    /// Displays, each split one as its outputs (ADR-0003).
    pub(crate) fn show_macro_displays(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let names: Vec<SharedString> = self
                .added_outputs()
                .iter()
                .map(|display| self.display_name(&display.label).into())
                .collect();
            ui.global::<Macros>()
                .set_display_names(ModelRc::new(VecModel::from(names)));
        }
        self.show_palette_values();
    }

    /// The name of the macro, prop, screen or timer `chosen` in a menu.
    fn choice_name(&self, choice: Choice, chosen: i64) -> String {
        match choice {
            Choice::Macro => self
                .macros
                .list
                .iter()
                .find(|entry| entry.id == chosen)
                .map(|entry| entry.name.clone()),
            Choice::Prop => self
                .macros
                .props
                .iter()
                .find(|(prop, _)| *prop == chosen)
                .map(|(_, name)| name.clone()),
            Choice::Screen => self
                .macros
                .screens
                .iter()
                .find(|(screen, _)| *screen == chosen)
                .map(|(_, name)| name.clone()),
            Choice::Timer => self
                .macros
                .timer_names
                .iter()
                .find(|(timer, _)| *timer == chosen)
                .map(|(_, name)| name.clone()),
        }
        .unwrap_or_else(|| "(deleted)".into())
    }

    /// Shows what the palette's blocks hold: two places for each kind, in
    /// order (only when it changed: names change rarely).
    pub(crate) fn show_palette_values(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let name_of = |choice: Choice, chosen: i64| self.choice_name(choice, chosen);
        let display_name = |label: &str| self.display_name(label);
        let values: Vec<SharedString> = (0..=LAST_KIND)
            .flat_map(|kind| self.macros.palette.values(kind))
            .map(|value| value_label(&value, &name_of, &display_name).into())
            .collect();
        let macros = ui.global::<Macros>();
        if macros
            .get_palette_values()
            .iter()
            .ne(values.iter().cloned())
        {
            macros.set_palette_values(ModelRc::new(VecModel::from(values)));
        }
    }

    /// Shows the canvas's blocks, where dragged ones would snap on, and
    /// the area the blocks cover (the view pans only over it).
    pub(crate) fn show_macro_canvas(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.global::<Macros>()
            .set_any_selected(!self.macros.canvas.selected.is_empty());
        let name_of = |choice: Choice, chosen: i64| self.choice_name(choice, chosen);
        let display_name = |label: &str| self.display_name(label);
        let places = self.macros.canvas.places_named(&name_of, &display_name);
        let rows = &self.macros.rows;
        for (id, place) in places.into_iter().enumerate() {
            let row = MacroBlock {
                kind: place.kind,
                x: place.x,
                y: place.y,
                shown: place.shown,
                dragged: place.dragged,
                selected: place.selected,
                value: place.value.as_str().into(),
                value2: place.value2.as_str().into(),
                body_height: place.body_height,
                depth: place.depth,
                else_height: place.else_height,
                value_kind: place.value_kind,
                value2_kind: place.value2_kind,
                has_condition: place.condition.is_some(),
                condition_left: place
                    .condition
                    .as_ref()
                    .map(|condition| condition.left.as_str().into())
                    .unwrap_or_default(),
                condition_left_kind: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.left_kind),
                condition_right: place
                    .condition
                    .as_ref()
                    .map(|condition| condition.right.as_str().into())
                    .unwrap_or_default(),
                condition_right_kind: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.right_kind),
                condition_negated: place
                    .condition
                    .as_ref()
                    .is_some_and(|condition| condition.negated),
                condition_timer: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.timer_check),
            };
            if id >= rows.row_count() {
                rows.push(row);
            } else if rows.row_data(id).as_ref() != Some(&row) {
                rows.set_row_data(id, row);
            }
        }
        let macros = ui.global::<Macros>();
        if !self.macros.attached {
            self.macros.attached = true;
            macros.set_blocks(ModelRc::from(self.macros.rows.clone()));
        }
        // A variable or "is" block being dragged: the window shows which
        // place it would go into (ADR-0014).
        match self.macros.canvas.dragged_value() {
            Some((kind, x, y)) => {
                macros.set_drag_kind(kind);
                macros.set_drag_x(x);
                macros.set_drag_y(y);
            }
            None => macros.set_drag_kind(-1),
        }
        match self.macros.canvas.ghost() {
            Some((kind, x, y)) => {
                macros.set_ghost_kind(kind);
                macros.set_ghost_x(x);
                macros.set_ghost_y(y);
                macros.set_ghost_shown(true);
            }
            None => macros.set_ghost_shown(false),
        }
        let bounds = self.macros.canvas.bounds();
        let (left, top, right, bottom) = bounds.unwrap_or_default();
        let changed = macros.get_has_content() != bounds.is_some()
            || (macros.get_content_left(), macros.get_content_top()) != (left, top)
            || (macros.get_content_right(), macros.get_content_bottom()) != (right, bottom);
        if changed {
            macros.set_has_content(bounds.is_some());
            macros.set_content_left(left);
            macros.set_content_top(top);
            macros.set_content_right(right);
            macros.set_content_bottom(bottom);
            macros.set_content_serial(macros.get_content_serial().wrapping_add(1));
        }
    }
}
