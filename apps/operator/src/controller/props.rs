//! The quick menu's props on Show (ADR-0010): every prop made in the
//! Overlays tab. A click lays it over every display, another takes it off.
//!
//! Which props are on is what the output engine reports, so props put on
//! screen by macros light up too.

use super::{Controller, THUMBNAIL_SIZE, to_slint_image};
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
pub(super) struct PropsState {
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
            let entries: Vec<PropEntry> = props
                .iter()
                .map(|(_, prop)| PropEntry {
                    name: prop.name.as_str().into(),
                    ..PropEntry::default()
                })
                .collect();
            self.props.model.set_vec(entries);
            for (index, (_, prop)) in props.iter().enumerate() {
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

    /// A prop was clicked: on every display, or off if it is on any.
    pub fn prop_clicked(&mut self, index: usize) {
        let Some((id, prop)) = self.props.listed.get(index) else {
            return;
        };
        self.link.send(if self.prop_is_on(*id) {
            Command::HideProp {
                prop: *id,
                display: None,
            }
        } else {
            Command::ShowProp {
                prop: *id,
                design: Box::new(prop.clone()),
                display: None,
            }
        });
    }

    /// Lights up the props that are on screen.
    pub(super) fn show_props_on(&self) {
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
    }

    /// A prop was deleted: off the screen, as nothing lists it any more.
    pub(super) fn prop_deleted(&self, id: DesignId) {
        if self.prop_is_on(id) {
            self.link.send(Command::HideProp {
                prop: id,
                display: None,
            });
        }
    }

    /// A prop's picture was drawn.
    pub(super) fn prop_drawn(&self, version: u64, index: usize, image: &RenderedSlide) {
        if version == self.props.version
            && let Some(entry) = self.props.model.row_data(index)
        {
            let picture = to_slint_image(image);
            self.props
                .model
                .set_row_data(index, PropEntry { picture, ..entry });
        }
    }

    /// Whether a prop is on any display.
    fn prop_is_on(&self, id: DesignId) -> bool {
        let displays: Vec<&str> = self
            .displays
            .iter()
            .filter(|display| display.added)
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
mod tests {
    use super::*;

    #[test]
    fn a_prop_is_on_until_no_display_has_it() {
        let every = |except: &[&str]| PropPlace::Every {
            except: except.iter().map(ToString::to_string).collect(),
        };
        let both = ["Front", "Lobby"];
        assert!(is_anywhere(&every(&[]), &both));
        assert!(is_anywhere(&every(&[]), &[]));
        assert!(is_anywhere(&every(&["Front"]), &both));
        assert!(!is_anywhere(&every(&both), &both));
        assert!(is_anywhere(&PropPlace::Only(vec!["Lobby".into()]), &both));
        assert!(!is_anywhere(&PropPlace::Only(Vec::new()), &both));
    }
}
