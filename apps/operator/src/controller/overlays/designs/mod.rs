//! The Overlays tab: props (ADR-0010), themes (ADR-0010) and screens
//! (ADR-0010), each made as one slide and kept in the library database,
//! edited with the slide editor.
//!
//! The Overlays tab uses the same editor as the Edit tab (`editor`
//! submodule): while it is open, the editor's slide is the selected
//! design's slide, and changes are saved to the database straight away.

pub(crate) mod drawing;
pub(crate) mod list;
pub(crate) mod options;
pub(crate) mod saving;
pub(crate) mod state;

use crate::controller::Controller;
use crate::controller::overlays::designs::list::noun;
use crate::ui::Editor;
use database::DesignKind;
use model::Design;
use slint::{ComponentHandle, ModelRc};

impl Controller {
    /// Gives the UI the designs list. Called once at startup, so the list
    /// is attached whenever the Overlays tab is first shown.
    pub(crate) fn attach_designs(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_designs(ModelRc::from(self.designs.model.clone()));
        }
    }

    /// The Overlays tab opened, or its section changed: reads that kind's
    /// designs the first time and selects the first one if none is.
    pub(crate) fn designs_opened(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_overlay_section(self.designs.section as i32);
        }
        self.show_can_paste_design();
        let Some(kind) = self.design_kind() else {
            self.show_designs();
            self.show_current_design();
            return;
        };
        if !self.designs.lists.contains_key(&kind) {
            let list = match self.database().map(|database| database.designs(kind)) {
                Some(Ok(list)) => list,
                Some(Err(error)) => {
                    crate::controller::window::show_error(
                        &format!("Couldn't read the {}s", noun(kind)),
                        &error.to_string(),
                    );
                    Vec::new()
                }
                None => Vec::new(),
            };
            self.designs.lists.insert(kind, list);
        }
        let count = self.design_list().len();
        match self.designs.current.get(&kind).copied() {
            _ if count == 0 => {
                self.designs.current.remove(&kind);
            }
            None => {
                self.designs.current.insert(kind, 0);
            }
            Some(current) => {
                self.designs.current.insert(kind, current.min(count - 1));
            }
        }
        if let Some(design) = self.current_design().cloned() {
            self.designs.history.reset(design);
        }
        self.show_designs();
        self.show_current_design();
    }

    /// The design being edited.
    pub(crate) fn current_design(&self) -> Option<&Design> {
        let index = *self.designs.current.get(&self.design_kind()?)?;
        self.design_list().get(index).map(|(_, design)| design)
    }

    pub(crate) fn current_design_mut(&mut self) -> Option<&mut Design> {
        let kind = self.design_kind()?;
        let index = *self.designs.current.get(&kind)?;
        self.designs
            .lists
            .get_mut(&kind)?
            .get_mut(index)
            .map(|(_, design)| design)
    }

    /// The Overlays tab's section and the design being edited in it, to
    /// tell designs apart.
    pub(crate) fn design_place(&self) -> Option<(usize, usize)> {
        let kind = self.design_kind()?;
        Some((self.designs.section, *self.designs.current.get(&kind)?))
    }

    /// True while a theme is being edited (its text boxes have the Config
    /// section, ADR-0010).
    pub(crate) fn editing_theme(&self) -> bool {
        self.design_kind() == Some(DesignKind::Theme) && self.current_design().is_some()
    }

    /// True while a screen is being edited (its elements have the Config
    /// section's text source and class, ADR-0010).
    pub(crate) fn editing_screen(&self) -> bool {
        self.design_kind() == Some(DesignKind::Screen) && self.current_design().is_some()
    }

    /// The slides of the designs' undo history and clipboard, whose
    /// pictures and videos must be kept (the designs themselves keep theirs
    /// in the database).
    pub(crate) fn design_slides_in_use(&self) -> Vec<&model::Slide> {
        let states = self.designs.history.states();
        let copied = self.designs.clipboard.iter().map(|(_, design)| design);
        states.chain(copied).map(|design| &design.slide).collect()
    }

    /// Shows which design is selected, its name and aspect ratio.
    fn show_current_design(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let current = self
            .design_kind()
            .and_then(|kind| self.designs.current.get(&kind).copied());
        editor.set_current_design(current.map_or(-1, |index| index as i32));
        let design = self.current_design();
        editor.set_design_name(
            design
                .map(|design| design.name.clone())
                .unwrap_or_default()
                .into(),
        );
        editor.set_design_size_index(design.map_or(0, |design| {
            crate::controller::settings::deck_defaults::preset_index(design.slide_size)
        }));
        editor.set_design_hide_slide(design.is_some_and(|design| design.hide_slide));
        // A new list each time, so every box shows what is saved.
        let kinds = design.map(|design| design.hidden_kinds).unwrap_or_default();
        let row = |name: &str, checked: bool| crate::ui::KindRow {
            name: name.into(),
            checked,
        };
        let all = vec![row("Select All", kinds == model::HiddenKinds::ALL)];
        let rows = vec![
            row("Text boxes", kinds.text),
            row("Shapes", kinds.shapes),
            row("Images", kinds.images),
            row("Videos", kinds.videos),
            row("Live input", kinds.live_inputs),
        ];
        editor.set_design_hide_all(slint::ModelRc::new(slint::VecModel::from(all)));
        editor.set_design_hidden_kinds(slint::ModelRc::new(slint::VecModel::from(rows)));
        editor.set_design_hide_by_class(design.is_some_and(|design| design.hide_by_class));
        let classes: Vec<slint::SharedString> = design
            .map(|design| {
                design
                    .hidden_classes
                    .iter()
                    .map(|class| class.into())
                    .collect()
            })
            .unwrap_or_default();
        editor.set_design_hidden_classes(slint::ModelRc::new(slint::VecModel::from(classes)));
        let transition = crate::controller::settings::transitions::ShownTransition::of_prop(
            &self
                .current_prop_transition()
                .unwrap_or(model::PROP_TRANSITION),
        );
        editor.set_prop_transition(transition.kind);
        editor.set_prop_transition_time(transition.time.into());
        editor.set_prop_direction(transition.direction);
        // A screen's own transition (ADR-0010).
        let own = design
            .filter(|_| self.design_kind() == Some(database::DesignKind::Screen))
            .and_then(|design| design.transition);
        let shown =
            crate::controller::settings::transitions::ShownTransition::of(&own.unwrap_or_default());
        editor.set_screen_transition_on(own.is_some());
        editor.set_screen_transition(shown.kind);
        editor.set_screen_transition_time(shown.time.into());
        editor.set_screen_direction(shown.direction);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/overlays/designs.rs"]
mod tests;
