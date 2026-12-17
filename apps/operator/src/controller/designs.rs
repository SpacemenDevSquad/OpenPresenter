//! The Overlays tab: props (ADR-0010), themes (ADR-0010) and screens
//! (ADR-0010), each made as one slide and kept in the library database,
//! edited with the slide editor.
//!
//! The Overlays tab uses the same editor as the Edit tab (`editor`
//! submodule): while it is open, the editor's slide is the selected
//! design's slide, and changes are saved to the database straight away.

use super::history::History;
use super::{Controller, THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Purpose};
use crate::{DesignData, Editor};
use database::{DesignId, DesignKind};
use model::{Design, SlideSize};
use slide_render::RenderedSlide;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::collections::HashMap;
use std::rc::Rc;

/// The Overlays tab's left-sidebar tabs, in order.
const SECTIONS: [DesignKind; 3] = [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen];

/// The props and themes, and which one is being edited.
pub(super) struct DesignsState {
    /// The left sidebar's tab (an index into [`SECTIONS`]).
    section: usize,
    /// Each kind's designs in list order, once read from the database (the
    /// first time its list is shown: startup does the minimum).
    lists: HashMap<DesignKind, Vec<(DesignId, Design)>>,
    /// Each kind's design being edited (its place in the list).
    current: HashMap<DesignKind, usize>,
    /// Undo history of the design being edited.
    history: History<Design>,
    /// The list the sidebar shows (the current section's).
    model: Rc<VecModel<DesignData>>,
    /// Bumped when the list shown changes, so late thumbnails are ignored.
    version: u64,
    /// A copied prop or theme, and which it is: it pastes only into its
    /// own list (props and themes stay separate).
    clipboard: Option<(DesignKind, Design)>,
}

impl Default for DesignsState {
    fn default() -> Self {
        Self {
            section: 0,
            lists: HashMap::new(),
            current: HashMap::new(),
            history: History::default(),
            model: Rc::new(VecModel::default()),
            version: 0,
            clipboard: None,
        }
    }
}

impl Controller {
    // ---------------------------------------------------------------------
    // From the UI
    // ---------------------------------------------------------------------

    /// A tab in the Overlays sidebar was clicked: Props, Themes or Screens.
    pub fn set_overlay_section(&mut self, section: usize) {
        if section >= SECTIONS.len() || section == self.designs.section {
            return;
        }
        self.editor_end_typing();
        self.designs.section = section;
        self.designs_opened();
        self.editor_design_changed();
    }

    /// The sidebar's + button: adds an empty prop or theme and edits it.
    pub fn add_design(&mut self) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        let name = next_name(
            kind,
            self.design_list()
                .iter()
                .map(|(_, design)| design.name.as_str()),
        );
        self.insert_design(Design::new(name));
    }

    /// Adds a copy of `design` to the list shown, named `Name [1]` (or the
    /// next free number).
    fn add_design_copy(&mut self, mut design: Design) {
        let names: Vec<String> = self
            .design_list()
            .iter()
            .map(|(_, design)| design.name.clone())
            .collect();
        design.name =
            model::duplicate_title(&design.name, |name| names.iter().any(|taken| taken == name));
        self.insert_design(design);
    }

    /// Adds `design` to the end of the list shown and edits it.
    fn insert_design(&mut self, design: Design) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        self.editor_end_typing();
        let Some(database) = self.database() else {
            return;
        };
        match database.add_design(kind, &design) {
            Ok(id) => {
                let list = self.designs.lists.entry(kind).or_default();
                list.push((id, design));
                let index = list.len() - 1;
                self.show_designs();
                self.select_design(index);
            }
            Err(error) => super::show_error(
                &format!("Couldn't add the {}", noun(kind)),
                &error.to_string(),
            ),
        }
    }

    /// A design's right-click menu → Copy.
    pub fn copy_design(&mut self, index: usize) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        let Some((_, design)) = self.design_list().get(index) else {
            return;
        };
        self.designs.clipboard = Some((kind, design.clone()));
        self.show_can_paste_design();
    }

    /// Right-click → Paste: adds a copy of the copied prop (in Props) or
    /// theme (in Themes) to the end of the list, and edits it. A prop
    /// doesn't paste into Themes, nor a theme into Props.
    pub fn paste_design(&mut self) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        if let Some((copied, design)) = self.designs.clipboard.clone()
            && copied == kind
        {
            self.add_design_copy(design);
        }
    }

    /// Right-click → Duplicate: adds a copy of the design to the end of the
    /// list, and edits it.
    pub fn duplicate_design(&mut self, index: usize) {
        if let Some((_, design)) = self.design_list().get(index).cloned() {
            self.add_design_copy(design);
        }
    }

    /// A design was clicked in the list.
    pub fn select_design(&mut self, index: usize) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        self.editor_end_typing();
        let Some((_, design)) = self.design_list().get(index) else {
            return;
        };
        let design = design.clone();
        self.designs.current.insert(kind, index);
        self.designs.history.reset(design);
        self.editor_design_changed();
        self.show_current_design();
    }

    /// A design's right-click menu → Delete.
    pub fn delete_design(&mut self, index: usize) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        self.editor_end_typing();
        let Some(&(id, _)) = self.design_list().get(index) else {
            return;
        };
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.delete_design(kind, id) {
            super::show_error(
                &format!("Couldn't delete the {}", noun(kind)),
                &error.to_string(),
            );
            return;
        }
        if let Some(list) = self.designs.lists.get_mut(&kind) {
            list.remove(index);
        }
        if kind == DesignKind::Prop {
            self.prop_deleted(id);
        }
        let count = self.design_list().len();
        match self.designs.current.get(&kind).copied() {
            _ if count == 0 => {
                self.designs.current.remove(&kind);
            }
            Some(current) if current > index => {
                self.designs.current.insert(kind, current - 1);
            }
            Some(current) => {
                self.designs.current.insert(kind, current.min(count - 1));
            }
            None => {}
        }
        if let Some(design) = self.current_design().cloned() {
            self.designs.history.reset(design);
        }
        self.show_designs();
        self.editor_design_changed();
        self.show_current_design();
        self.clean_up_images();
        // Its displays went back to the default look.
        if kind == DesignKind::Screen {
            self.send_screens();
        }
    }

    /// The Name field was left or Enter was pressed in it. An empty name
    /// puts the old one back.
    pub fn rename_design(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            self.show_current_design();
            return;
        }
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.name == name {
            return;
        }
        design.name = name.to_string();
        self.save_design();
        self.editor_refresh();
    }

    /// The Aspect ratio box: resizes the design (its elements are scaled
    /// to the new shape, as for a deck).
    pub fn set_design_size(&mut self, preset: usize) {
        let Some((_, size)) = SlideSize::PRESETS.get(preset).copied() else {
            return;
        };
        self.editor_end_typing();
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.slide_size == size {
            return;
        }
        design.slide = design.slide.scaled(design.slide_size, size);
        design.slide_size = size;
        self.save_design();
        self.editor_refresh();
        self.show_current_design();
    }

    // ---------------------------------------------------------------------
    // For the editor
    // ---------------------------------------------------------------------

    /// Gives the UI the designs list. Called once at startup, so the list
    /// is attached whenever the Overlays tab is first shown.
    pub(super) fn attach_designs(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_designs(ModelRc::from(self.designs.model.clone()));
        }
    }

    /// The Overlays tab opened, or its section changed: reads that kind's
    /// designs the first time and selects the first one if none is.
    pub(super) fn designs_opened(&mut self) {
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
                    super::show_error(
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
    pub(super) fn current_design(&self) -> Option<&Design> {
        let index = *self.designs.current.get(&self.design_kind()?)?;
        self.design_list().get(index).map(|(_, design)| design)
    }

    pub(super) fn current_design_mut(&mut self) -> Option<&mut Design> {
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
    pub(super) fn design_place(&self) -> Option<(usize, usize)> {
        let kind = self.design_kind()?;
        Some((self.designs.section, *self.designs.current.get(&kind)?))
    }

    /// True while a theme is being edited (its text boxes have the Config
    /// section, ADR-0010).
    pub(super) fn editing_theme(&self) -> bool {
        self.design_kind() == Some(DesignKind::Theme) && self.current_design().is_some()
    }

    /// True while a screen is being edited (its elements have the Config
    /// section's text source and class, ADR-0010).
    pub(super) fn editing_screen(&self) -> bool {
        self.design_kind() == Some(DesignKind::Screen) && self.current_design().is_some()
    }

    /// The SCREEN section's Override fade time checkbox (ADR-0010): on, the
    /// screen starts with the default fade time from Settings → Deck.
    pub fn set_design_fade_override(&mut self, on: bool) {
        let fade_ms = on.then(|| self.deck_defaults().fade_ms);
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.fade_ms.is_some() == on {
            return;
        }
        design.fade_ms = fade_ms;
        self.save_design();
        self.show_current_design();
    }

    /// Seconds were typed into the screen's fade time. Anything that isn't
    /// a number puts the field back.
    pub fn set_design_fade_text(&mut self, text: &str) {
        match super::deck_defaults::parse_seconds(text) {
            Some(fade_ms) => self.set_design_fade(fade_ms),
            None => self.show_current_design(),
        }
    }

    /// The screen's (or prop's) fade time arrows: a tenth of a second.
    pub fn step_design_fade(&mut self, step: i32) {
        if let Some(fade_ms) = self.current_fade_ms() {
            self.set_design_fade(super::editor::stepped_fade(fade_ms, step));
        }
    }

    /// The fade time the field shows: a screen's override (`None` when it
    /// has none), or a prop's fade on and off (its default if not set,
    /// ADR-0014).
    fn current_fade_ms(&self) -> Option<u32> {
        let prop = self.design_kind() == Some(DesignKind::Prop);
        let design = self.current_design()?;
        if prop {
            Some(design.fade_ms.unwrap_or(model::PROP_FADE_MS))
        } else {
            design.fade_ms
        }
    }

    fn set_design_fade(&mut self, fade_ms: u32) {
        let prop = self.design_kind() == Some(DesignKind::Prop);
        let Some(design) = self.current_design_mut() else {
            return;
        };
        // A screen's override must be on first; a prop always has one.
        if (design.fade_ms.is_none() && !prop) || design.fade_ms == Some(fade_ms) {
            self.show_current_design();
            return;
        }
        design.fade_ms = Some(fade_ms);
        self.save_design();
        self.show_current_design();
    }

    /// The SCREEN section's Hide slide checkbox (ADR-0010).
    pub fn set_design_hide_slide(&mut self, on: bool) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.hide_slide == on {
            return;
        }
        design.hide_slide = on;
        self.save_design();
        self.show_current_design();
    }

    /// A row of the screen's list of kinds to hide was ticked or unticked
    /// (ADR-0010): 0 "Select All" (every kind), then text boxes, shapes,
    /// images and videos.
    pub fn set_design_hidden_kind(&mut self, row: usize, on: bool) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        let kinds = &mut design.hidden_kinds;
        match row {
            0 => {
                *kinds = if on {
                    model::HiddenKinds::ALL
                } else {
                    model::HiddenKinds::from_bits(0)
                };
            }
            1 => kinds.text = on,
            2 => kinds.shapes = on,
            3 => kinds.images = on,
            4 => kinds.videos = on,
            _ => return,
        }
        self.save_design();
        self.show_current_design();
    }

    /// What the editor says it is editing.
    pub(super) fn design_title(&self) -> String {
        match (self.design_kind(), self.current_design()) {
            (None, _) => String::new(),
            (Some(kind), None) => format!("No {} yet: add one with +.", noun(kind)),
            (Some(kind), Some(design)) => format!(
                "{}: {}. Changes are saved straight away.",
                capitalized(noun(kind)),
                design.name
            ),
        }
    }

    /// Saves the edited design to the database (and records it for undo),
    /// and redraws its thumbnail.
    pub(super) fn save_design(&mut self) {
        if let Some(design) = self.current_design().cloned() {
            self.designs.history.commit(&design);
        }
        self.write_design();
    }

    /// ⌘Z in the Overlays tab.
    pub(super) fn undo_design(&mut self) {
        let Some(design) = self.current_design().cloned() else {
            return;
        };
        if let Some(previous) = self.designs.history.undo(&design) {
            self.restore_design(previous);
        }
    }

    /// ⌘⇧Z in the Overlays tab.
    pub(super) fn redo_design(&mut self) {
        let Some(design) = self.current_design().cloned() else {
            return;
        };
        if let Some(next) = self.designs.history.redo(&design) {
            self.restore_design(next);
        }
    }

    /// The slides of the designs' undo history and clipboard, whose
    /// pictures and videos must be kept (the designs themselves keep theirs
    /// in the database).
    pub(super) fn design_slides_in_use(&self) -> Vec<&model::Slide> {
        let states = self.designs.history.states();
        let copied = self.designs.clipboard.iter().map(|(_, design)| design);
        states.chain(copied).map(|design| &design.slide).collect()
    }

    /// A design's thumbnail was drawn.
    pub(super) fn design_thumbnail_drawn(
        &mut self,
        version: u64,
        index: usize,
        image: &RenderedSlide,
    ) {
        if version != self.designs.version {
            return;
        }
        if let Some(mut data) = self.designs.model.row_data(index) {
            data.thumbnail = to_slint_image(image);
            data.has_thumbnail = true;
            self.designs.model.set_row_data(index, data);
        }
    }

    // ---------------------------------------------------------------------
    // Inside
    // ---------------------------------------------------------------------

    /// Paste is offered only when what was copied belongs in the list
    /// shown.
    fn show_can_paste_design(&self) {
        let can_paste = matches!(
            (&self.designs.clipboard, self.design_kind()),
            (Some((copied, _)), Some(kind)) if *copied == kind
        );
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>().set_can_paste_design(can_paste);
        }
    }

    /// The kind of design the sidebar shows.
    fn design_kind(&self) -> Option<DesignKind> {
        SECTIONS.get(self.designs.section).copied()
    }

    fn design_list(&self) -> &[(DesignId, Design)] {
        self.design_kind()
            .and_then(|kind| self.designs.lists.get(&kind))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn restore_design(&mut self, design: Design) {
        if let Some(current) = self.current_design_mut() {
            *current = design;
        }
        self.write_design();
        self.editor_design_changed();
        self.show_current_design();
    }

    fn write_design(&mut self) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        let Some(&index) = self.designs.current.get(&kind) else {
            return;
        };
        let Some((id, design)) = self.design_list().get(index).cloned() else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.save_design(kind, id, &design)
        {
            super::show_error(
                &format!("Couldn't save the {}", noun(kind)),
                &error.to_string(),
            );
        }
        if let Some(mut data) = self.designs.model.row_data(index) {
            data.name = design.name.clone().into();
            self.designs.model.set_row_data(index, data);
        }
        self.request_design_thumbnail(index, &design);
        // Displays using this screen show the change (ADR-0010).
        if kind == DesignKind::Screen {
            self.send_screens();
        }
    }

    /// Shows the current section's list (thumbnails follow as they are
    /// drawn).
    fn show_designs(&mut self) {
        self.designs.version += 1;
        let list = self.design_list().to_vec();
        self.designs.model.set_vec(
            list.iter()
                .map(|(_, design)| DesignData {
                    name: design.name.clone().into(),
                    ..DesignData::default()
                })
                .collect::<Vec<_>>(),
        );
        for (index, (_, design)) in list.iter().enumerate() {
            self.request_design_thumbnail(index, design);
        }
    }

    fn request_design_thumbnail(&self, index: usize, design: &Design) {
        self.previews.request(previews::Job {
            purpose: Purpose::Design {
                version: self.designs.version,
                index,
            },
            slide: design.slide.clone(),
            slide_size: design.slide_size,
            caret_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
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
            super::deck_defaults::preset_index(design.slide_size)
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
        ];
        editor.set_design_hide_all(slint::ModelRc::new(slint::VecModel::from(all)));
        editor.set_design_hidden_kinds(slint::ModelRc::new(slint::VecModel::from(rows)));
        let fade_ms = design.and_then(|design| design.fade_ms);
        editor.set_design_fade_override(fade_ms.is_some());
        editor.set_design_fade_text(
            self.current_fade_ms()
                .map(super::deck_defaults::format_seconds)
                .unwrap_or_default()
                .into(),
        );
    }
}

/// What one design of `kind` is called.
fn noun(kind: DesignKind) -> &'static str {
    match kind {
        DesignKind::Prop => "prop",
        DesignKind::Theme => "theme",
        DesignKind::Screen => "screen",
    }
}

fn capitalized(word: &str) -> String {
    let mut characters = word.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

/// "Prop N" (or "Theme N") with the first N not already used.
fn next_name<'a>(kind: DesignKind, names: impl Iterator<Item = &'a str> + Clone) -> String {
    let base = capitalized(noun(kind));
    (1..)
        .map(|number| format!("{base} {number}"))
        .find(|name| !names.clone().any(|used| used == name))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_designs_get_the_first_free_number() {
        assert_eq!(next_name(DesignKind::Prop, [].into_iter()), "Prop 1");
        assert_eq!(
            next_name(DesignKind::Prop, ["Prop 1", "Logo"].into_iter()),
            "Prop 2"
        );
        assert_eq!(
            next_name(DesignKind::Theme, ["Prop 1"].into_iter()),
            "Theme 1"
        );
        assert_eq!(
            next_name(DesignKind::Theme, ["Theme 2"].into_iter()),
            "Theme 1"
        );
    }
}
