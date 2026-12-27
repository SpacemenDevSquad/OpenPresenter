//! Who else is editing the playlist (ADR-0024): their faces in the top
//! bar.

use super::people::{color_from_number, initials};
use super::wire::Person;
use crate::controller::Controller;
use crate::ui;
use slint::{ComponentHandle, VecModel};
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
        let faces: Vec<ui::PersonIcon> = self
            .other_people()
            .into_iter()
            .map(|person| ui::PersonIcon {
                initials: initials(&person.name).into(),
                name: person.name.as_str().into(),
                color: color_from_number(person.color),
            })
            .collect();
        let mirroring = ui.global::<ui::Mirroring>();
        mirroring.set_people(Rc::new(VecModel::from(faces)).into());
        let hosting = &self.mirroring.hosting;
        mirroring.set_hosting(!hosting.mirrors.is_empty() || !hosting.pairing.is_empty());
    }
}
