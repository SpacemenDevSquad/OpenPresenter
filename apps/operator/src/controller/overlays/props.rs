//! The quick menu's props on Show (ADR-0010): every prop made in the
//! Overlays tab. A click lays it over every display, another takes it off.
//!
//! Which props are on is what the output engine reports, so props put on
//! screen by macros light up too. Remotes see the same list (ADR-0023).

use crate::controller::Controller;
use crate::controller::mirroring::wire::QuickAction;
use crate::controller::show::grid::{THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{Job, Purpose};
use crate::ui::{PropEntry, Props};
use database::{DesignId, DesignKind};
use model::Design;
use protocol::{Command, PropPlace};
use slide_render::RenderedSlide;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The props listed.
#[derive(Default)]
pub(crate) struct PropsState {
    /// As they were when last listed, to draw them again only once changed.
    listed: Vec<(DesignId, Design)>,
    model: Rc<VecModel<PropEntry>>,
    /// Goes up with every new list, so late pictures of an old one are
    /// ignored.
    version: u64,
}

impl Controller {
    /// The props came into view: lists them as they are now.
    pub fn props_opened(&mut self) {
        // A mirror shows its master's (ADR-0024).
        if self.is_mirror() {
            return;
        }
        let props = match self.database().map(|data| data.designs(DesignKind::Prop)) {
            Some(Ok(props)) => props,
            Some(Err(error)) => {
                tracing::error!(%error, "couldn't read the props");
                return;
            }
            None => return,
        };
        if props != self.props.listed {
            self.props.version += 1;
            // A prop that is the same as before keeps its picture.
            let kept: Vec<Option<slint::Image>> = props
                .iter()
                .map(|listed| {
                    let before = self.props.listed.iter().position(|old| old == listed)?;
                    self.props.model.row_data(before).map(|entry| entry.picture)
                })
                .collect();
            let entries: Vec<PropEntry> = props
                .iter()
                .zip(&kept)
                .map(|((_, prop), picture)| PropEntry {
                    name: prop.name.as_str().into(),
                    picture: picture.clone().unwrap_or_default(),
                    ..PropEntry::default()
                })
                .collect();
            self.props.model.set_vec(entries);
            for (index, (_, prop)) in props.iter().enumerate() {
                if kept[index].is_some() {
                    continue;
                }
                self.previews.request(Job {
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
            self.props.listed = props;
        }
        self.show_props_on();
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Props>()
                .set_entries(ModelRc::from(self.props.model.clone()));
        }
    }

    /// Lists the props again, every one drawn anew.
    pub(crate) fn redraw_props(&mut self) {
        self.props.listed.clear();
        self.props_opened();
    }

    /// A prop was clicked: on every display, or off if it is on any.
    pub fn prop_clicked(&mut self, index: usize) {
        if self.quick_on_master(|menu| {
            let prop = menu.props.get(index)?;
            Some(QuickAction::SetProp {
                id: prop.id,
                on: !prop.on,
            })
        }) {
            return;
        }
        if let Some((id, _)) = self.props.listed.get(index) {
            self.set_prop(*id, !self.prop_is_on(*id));
        }
    }

    /// Puts prop `id` on every display, or takes it off everywhere. Nothing
    /// happens if it already is, or isn't listed.
    pub(crate) fn set_prop(&mut self, id: DesignId, on: bool) {
        let Some((_, prop)) = self.props.listed.iter().find(|(listed, _)| *listed == id) else {
            return;
        };
        if self.prop_is_on(id) == on {
            return;
        }
        self.link.send(if on {
            Command::ShowProp {
                prop: id,
                design: Box::new(prop.clone()),
                display: None,
            }
        } else {
            Command::HideProp {
                prop: id,
                display: None,
            }
        });
    }

    /// The props as remotes see them.
    pub(crate) fn remote_props(&self) -> Vec<network::PropButton> {
        self.props
            .listed
            .iter()
            .map(|(id, prop)| network::PropButton {
                id: *id,
                name: prop.name.clone(),
                on: self.prop_is_on(*id),
            })
            .collect()
    }

    /// Lights up the props that are on screen.
    pub(crate) fn show_props_on(&self) {
        for (index, (id, _)) in self.props.listed.iter().enumerate() {
            let on = self.prop_is_on(*id);
            if let Some(entry) = self.props.model.row_data(index)
                && entry.on != on
            {
                self.props
                    .model
                    .set_row_data(index, PropEntry { on, ..entry });
            }
        }
        self.send_controls();
    }

    /// A prop was deleted: off the screen, as nothing lists it any more.
    pub(crate) fn prop_deleted(&self, id: DesignId) {
        if self.prop_is_on(id) {
            self.link.send(Command::HideProp {
                prop: id,
                display: None,
            });
        }
    }

    /// A prop's picture was drawn.
    pub(crate) fn prop_drawn(&self, version: u64, index: usize, image: &RenderedSlide) {
        if version == self.props.version
            && let Some(entry) = self.props.model.row_data(index)
        {
            let picture = to_slint_image(image);
            self.props
                .model
                .set_row_data(index, PropEntry { picture, ..entry });
            if let Some((id, _)) = self.props.listed.get(index) {
                self.send_prop_picture(*id, image);
                self.mirroring_prop_drawn(*id, image);
            }
        }
    }

    /// Whether a prop is on any display.
    fn prop_is_on(&self, id: DesignId) -> bool {
        let outputs = self.added_outputs();
        let displays: Vec<&str> = outputs
            .iter()
            .map(|display| display.label.as_str())
            .collect();
        self.props_on_screen
            .iter()
            .any(|shown| shown.prop == id && is_anywhere(&shown.place, &displays))
    }
}

/// Whether `place` is on any of `displays`. With none added, a prop put on
/// every display counts as on: it shows as soon as there is one.
fn is_anywhere(place: &PropPlace, displays: &[&str]) -> bool {
    match place {
        PropPlace::Every { .. } if displays.is_empty() => true,
        PropPlace::Every { .. } => displays.iter().any(|label| place.on(label)),
        PropPlace::Only(labels) => !labels.is_empty(),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/overlays/props.rs"]
mod tests;
