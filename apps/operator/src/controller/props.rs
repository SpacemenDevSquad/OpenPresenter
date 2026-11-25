//! The Props tab (ADR-0024): the list of props and editing them with the
//! slide editor. A prop is one slide, kept in the library database.
//!
//! The Props tab uses the same editor as the Edit tab (`editor`
//! submodule): while it is open, the editor's slide is the selected prop's
//! slide, and changes are saved to the database straight away.

use super::history::History;
use super::{Controller, THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Purpose};
use crate::{Editor, PropData};
use database::PropId;
use model::{ImageId, Prop};
use slide_render::RenderedSlide;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The props and which one is being edited.
pub(super) struct PropsState {
    /// Every prop, in list order, once read from the database (the first
    /// time the Props tab opens: startup does the minimum).
    list: Option<Vec<(PropId, Prop)>>,
    /// The prop being edited (its place in the list).
    current: Option<usize>,
    /// Undo history of the prop being edited.
    history: History<Prop>,
    /// The list the Props tab shows.
    model: Rc<VecModel<PropData>>,
    /// Bumped when the list changes, so late thumbnails are ignored.
    version: u64,
}

impl Default for PropsState {
    fn default() -> Self {
        Self {
            list: None,
            current: None,
            history: History::default(),
            model: Rc::new(VecModel::default()),
            version: 0,
        }
    }
}

impl Controller {
    // ---------------------------------------------------------------------
    // From the UI
    // ---------------------------------------------------------------------

    /// The Props tab's + button: adds an empty prop and edits it.
    pub fn add_prop(&mut self) {
        self.editor_end_typing();
        let list = self.props_list();
        let name = next_prop_name(list.iter().map(|(_, prop)| prop.name.as_str()));
        let prop = Prop::new(name);
        let Some(database) = self.database() else {
            return;
        };
        match database.add_prop(&prop) {
            Ok(id) => {
                let list = self.props.list.get_or_insert_with(Vec::new);
                list.push((id, prop));
                let index = list.len() - 1;
                self.show_props();
                self.select_prop(index);
            }
            Err(error) => super::show_error("Couldn't add the prop", &error.to_string()),
        }
    }

    /// A prop was clicked in the list.
    pub fn select_prop(&mut self, index: usize) {
        self.editor_end_typing();
        let Some((_, prop)) = self.props_list().get(index) else {
            return;
        };
        let prop = prop.clone();
        self.props.current = Some(index);
        self.props.history.reset(prop);
        self.editor_prop_changed();
        self.show_current_prop();
    }

    /// A prop's right-click menu → Delete.
    pub fn delete_prop(&mut self, index: usize) {
        self.editor_end_typing();
        let Some(&(id, _)) = self.props_list().get(index) else {
            return;
        };
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.delete_prop(id) {
            super::show_error("Couldn't delete the prop", &error.to_string());
            return;
        }
        if let Some(list) = &mut self.props.list {
            list.remove(index);
        }
        let count = self.props_list().len();
        self.props.current = match self.props.current {
            _ if count == 0 => None,
            Some(current) if current > index => Some(current - 1),
            Some(current) => Some(current.min(count - 1)),
            None => None,
        };
        if let Some(prop) = self.current_prop().cloned() {
            self.props.history.reset(prop);
        }
        self.show_props();
        self.editor_prop_changed();
        self.show_current_prop();
        self.clean_up_images();
    }

    /// The prop's Name field was left or Enter was pressed in it. An empty
    /// name puts the old one back.
    pub fn rename_prop(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            self.show_current_prop();
            return;
        }
        let Some(prop) = self.current_prop_mut() else {
            return;
        };
        if prop.name == name {
            return;
        }
        prop.name = name.to_string();
        self.save_prop();
    }

    // ---------------------------------------------------------------------
    // For the editor
    // ---------------------------------------------------------------------

    /// Gives the UI the props list. Called once at startup, so the list is
    /// attached whenever the Props tab is first shown.
    pub(super) fn attach_props(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_props(ModelRc::from(self.props.model.clone()));
        }
    }

    /// The Props tab opened: reads the props the first time and selects
    /// the first one if none is.
    pub(super) fn props_opened(&mut self) {
        if self.props.list.is_none() {
            let list = match self.database().map(database::Database::props) {
                Some(Ok(list)) => list,
                Some(Err(error)) => {
                    super::show_error("Couldn't read the props", &error.to_string());
                    Vec::new()
                }
                None => Vec::new(),
            };
            self.props.list = Some(list);
            self.show_props();
        }
        let count = self.props_list().len();
        self.props.current = match self.props.current {
            _ if count == 0 => None,
            None => Some(0),
            Some(current) => Some(current.min(count - 1)),
        };
        if let Some(prop) = self.current_prop().cloned() {
            self.props.history.reset(prop);
        }
        self.show_current_prop();
    }

    /// The prop being edited.
    pub(super) fn current_prop(&self) -> Option<&Prop> {
        self.props_list()
            .get(self.props.current?)
            .map(|(_, prop)| prop)
    }

    pub(super) fn current_prop_mut(&mut self) -> Option<&mut Prop> {
        let current = self.props.current?;
        self.props
            .list
            .as_mut()?
            .get_mut(current)
            .map(|(_, prop)| prop)
    }

    /// Saves the edited prop to the database (and records it for undo),
    /// and redraws its thumbnail.
    pub(super) fn save_prop(&mut self) {
        if let Some(prop) = self.current_prop().cloned() {
            self.props.history.commit(&prop);
        }
        self.write_prop();
    }

    /// ⌘Z in the Props tab.
    pub(super) fn undo_prop(&mut self) {
        let Some(prop) = self.current_prop().cloned() else {
            return;
        };
        if let Some(previous) = self.props.history.undo(&prop) {
            self.restore_prop(previous);
        }
    }

    /// ⌘⇧Z in the Props tab.
    pub(super) fn redo_prop(&mut self) {
        let Some(prop) = self.current_prop().cloned() else {
            return;
        };
        if let Some(next) = self.props.history.redo(&prop) {
            self.restore_prop(next);
        }
    }

    /// Pictures the props' undo history uses (the props themselves keep
    /// theirs in the database).
    pub(super) fn prop_images_in_use(&self) -> Vec<ImageId> {
        model::images_used(self.props.history.states().map(|prop| &prop.slide))
    }

    /// A prop's thumbnail was drawn.
    pub(super) fn prop_thumbnail_drawn(
        &mut self,
        version: u64,
        index: usize,
        image: &RenderedSlide,
    ) {
        if version != self.props.version {
            return;
        }
        if let Some(mut data) = self.props.model.row_data(index) {
            data.thumbnail = to_slint_image(image);
            data.has_thumbnail = true;
            self.props.model.set_row_data(index, data);
        }
    }

    // ---------------------------------------------------------------------
    // Inside
    // ---------------------------------------------------------------------

    fn props_list(&self) -> &[(PropId, Prop)] {
        self.props.list.as_deref().unwrap_or_default()
    }

    fn restore_prop(&mut self, prop: Prop) {
        if let Some(current) = self.current_prop_mut() {
            *current = prop;
        }
        self.write_prop();
        self.editor_prop_changed();
        self.show_current_prop();
    }

    fn write_prop(&mut self) {
        let Some(current) = self.props.current else {
            return;
        };
        let Some((id, prop)) = self.props_list().get(current).cloned() else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.save_prop(id, &prop)
        {
            super::show_error("Couldn't save the prop", &error.to_string());
        }
        if let Some(mut data) = self.props.model.row_data(current) {
            data.name = prop.name.clone().into();
            self.props.model.set_row_data(current, data);
        }
        self.request_prop_thumbnail(current, &prop);
    }

    /// Shows the props list (thumbnails follow as they are drawn).
    fn show_props(&mut self) {
        self.props.version += 1;
        let list = self.props_list().to_vec();
        self.props.model.set_vec(
            list.iter()
                .map(|(_, prop)| PropData {
                    name: prop.name.clone().into(),
                    ..PropData::default()
                })
                .collect::<Vec<_>>(),
        );
        for (index, (_, prop)) in list.iter().enumerate() {
            self.request_prop_thumbnail(index, prop);
        }
    }

    fn request_prop_thumbnail(&self, index: usize, prop: &Prop) {
        self.previews.request(previews::Job {
            purpose: Purpose::Prop {
                version: self.props.version,
                index,
            },
            slide: prop.slide.clone(),
            slide_size: prop.slide_size,
            caret_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
    }

    /// Shows which prop is selected and its name.
    fn show_current_prop(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        editor.set_current_prop(self.props.current.map_or(-1, |index| index as i32));
        editor.set_prop_name(
            self.current_prop()
                .map(|prop| prop.name.clone())
                .unwrap_or_default()
                .into(),
        );
    }
}

/// "Prop N" with the first N not already used.
fn next_prop_name<'a>(names: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..)
        .map(|number| format!("Prop {number}"))
        .find(|name| !names.clone().any(|used| used == name))
        .unwrap_or_else(|| "Prop".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_props_get_the_first_free_number() {
        assert_eq!(next_prop_name([].into_iter()), "Prop 1");
        assert_eq!(next_prop_name(["Prop 1", "Logo"].into_iter()), "Prop 2");
        assert_eq!(next_prop_name(["Prop 2"].into_iter()), "Prop 1");
    }
}
