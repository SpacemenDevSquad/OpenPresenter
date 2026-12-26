//! Adding, copying, renaming and deleting designs.

use crate::controller::Controller;
use crate::controller::overlays::designs::state::SECTIONS;
use crate::ui::{DesignData, Editor};
use database::{DesignId, DesignKind};
use model::Design;
use slint::ComponentHandle;

impl Controller {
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
            Err(error) => crate::controller::window::show_error(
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
            crate::controller::window::show_error(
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

    /// What the editor says it is editing.
    pub(crate) fn design_title(&self) -> String {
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

    /// Paste is offered only when what was copied belongs in the list
    /// shown.
    pub(crate) fn show_can_paste_design(&self) {
        let can_paste = matches!(
            (&self.designs.clipboard, self.design_kind()),
            (Some((copied, _)), Some(kind)) if *copied == kind
        );
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>().set_can_paste_design(can_paste);
        }
    }

    /// The kind of design the sidebar shows.
    pub(crate) fn design_kind(&self) -> Option<DesignKind> {
        SECTIONS.get(self.designs.section).copied()
    }

    pub(crate) fn design_list(&self) -> &[(DesignId, Design)] {
        self.design_kind()
            .and_then(|kind| self.designs.lists.get(&kind))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// Shows the current section's list (thumbnails follow as they are
    /// drawn).
    pub(crate) fn show_designs(&mut self) {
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
        self.props_changed_for_remotes();
    }
}

/// What one design of `kind` is called.
pub(crate) fn noun(kind: DesignKind) -> &'static str {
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
pub(crate) fn next_name<'a>(
    kind: DesignKind,
    names: impl Iterator<Item = &'a str> + Clone,
) -> String {
    let base = capitalized(noun(kind));
    (1..)
        .map(|number| format!("{base} {number}"))
        .find(|name| !names.clone().any(|used| used == name))
        .unwrap_or(base)
}
