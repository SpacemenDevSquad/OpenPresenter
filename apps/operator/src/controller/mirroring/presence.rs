//! Who else is editing the playlist (ADR-0024): their faces in the top
//! bar, and on the slides they have open, which take the color of
//! whoever there changed the playlist last.

use super::people::{color_from_number, initials};
use super::wire::Person;
use crate::controller::Controller;
use crate::ui;
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

impl Controller {
    /// The others editing the playlist, this person left out.
    pub(crate) fn other_people(&self) -> Vec<&Person> {
        match &self.mirroring.joined {
            Some(joined) if joined.welcomed() => joined
                .people
                .iter()
                .filter(|person| person.id != joined.me)
                .collect(),
            Some(_) => Vec::new(),
            None => self
                .mirroring
                .hosting
                .mirrors
                .iter()
                .map(|mirror| &mirror.person)
                .collect(),
        }
    }

    /// Shows the others' faces, and whether mirrors are connected here.
    pub(crate) fn show_people(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let faces: Vec<ui::PersonIcon> = self.other_people().into_iter().map(face).collect();
        let mirroring = ui.global::<ui::Mirroring>();
        mirroring.set_people(Rc::new(VecModel::from(faces)).into());
        let hosting = &self.mirroring.hosting;
        mirroring.set_hosting(!hosting.mirrors.is_empty() || !hosting.pairing.is_empty());
    }

    /// Who else has the slide tagged `tag` open: their faces, and the
    /// color of whoever of them changed the playlist last.
    pub(crate) fn slide_presence(&self, tag: u64) -> (Vec<ui::PersonIcon>, Option<Color>) {
        let (on_it, latest) = on_slide(self.other_people(), tag);
        let color = latest.map(|person| color_from_number(person.color));
        (on_it.into_iter().map(face).collect(), color)
    }

    /// Shows who is on which slide in the slide grid and the editor's
    /// slide list, changing only the slides that differ.
    pub(crate) fn show_slide_presence(&self) {
        if self.viewing.is_some() {
            return;
        }
        let slides = self.presentation.items.iter().map(|item| &item.slides);
        for (model, slides) in self.slide_models.iter().zip(slides) {
            for (row, slide) in slides.iter().enumerate() {
                let Some(mut data) = model.row_data(row) else {
                    continue;
                };
                let (faces, color) = self.slide_presence(slide.tag.raw());
                let same_faces = data.faces.row_count() == faces.len()
                    && data
                        .faces
                        .iter()
                        .zip(&faces)
                        .all(|(shown, face)| shown == *face);
                if same_faces
                    && data.editing == color.is_some()
                    && data.editing_color == color.unwrap_or_default()
                {
                    continue;
                }
                set_presence(&mut data, faces, color);
                model.set_row_data(row, data);
            }
        }
    }
}

/// Who of `people` has the slide tagged `tag` open, and who of them
/// changed the playlist last (the first of them, if nobody did).
pub(crate) fn on_slide(people: Vec<&Person>, tag: u64) -> (Vec<&Person>, Option<&Person>) {
    let on_it: Vec<&Person> = people
        .into_iter()
        .filter(|person| person.slide == Some(tag))
        .collect();
    let mut latest = on_it.first().copied();
    for person in &on_it {
        if latest.is_some_and(|known| person.last_edit > known.last_edit) {
            latest = Some(person);
        }
    }
    (on_it, latest)
}

/// `person`'s face.
fn face(person: &Person) -> ui::PersonIcon {
    ui::PersonIcon {
        initials: initials(&person.name).into(),
        name: person.name.as_str().into(),
        color: color_from_number(person.color),
    }
}

/// Puts who is on a slide into its card.
pub(crate) fn set_presence(
    data: &mut ui::SlideData,
    faces: Vec<ui::PersonIcon>,
    color: Option<Color>,
) {
    data.editing = color.is_some();
    data.editing_color = color.unwrap_or_default();
    data.faces = ModelRc::new(VecModel::from(faces));
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/presence.rs"]
mod tests;
