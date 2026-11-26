//! The editor's LIVE VIDEO section (ADR-0073): which camera or capture
//! card a Live Video element shows, which sound input plays with it, and
//! how loud.
//!
//! The lists of cameras and sound inputs take GStreamer a moment, so they
//! are made on a background thread each time a Live Video element is
//! selected, and the section fills in when they arrive. A chosen device
//! that isn't plugged in stays in its list, marked so.

use super::super::Controller;
use crate::Editor;
use model::{Element, InputDevice, LiveVideoBox};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

/// The cameras and sound inputs plugged in, as last listed.
#[derive(Debug, Clone, Default)]
pub(in crate::controller) struct LiveInputs {
    pub(in crate::controller) cameras: Vec<InputDevice>,
    pub(in crate::controller) sounds: Vec<InputDevice>,
}

/// What each entry of the Camera and Sound menus chooses: `None` first
/// (no camera, no sound), then each device.
#[derive(Debug, Clone, Default)]
pub(in crate::controller) struct LiveChoices {
    cameras: Vec<Option<InputDevice>>,
    sounds: Vec<Option<InputDevice>>,
}

impl Controller {
    /// "+ Add Element" → Live Video: a live picture with the first camera
    /// listed (or none yet), in the middle of the slide.
    pub(super) fn editor_add_live_video(&mut self) {
        let mut live = LiveVideoBox::new_on(self.editor_slide_size());
        live.camera = self.editor.live_inputs.cameras.first().cloned();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(Element::LiveVideo(live));
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The selected Live Video elements (all of the selection, or none).
    fn selected_live(&self) -> Vec<LiveVideoBox> {
        let selected = self.selected_elements();
        let live: Vec<LiveVideoBox> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::LiveVideo(live) => Some(live.clone()),
                _ => None,
            })
            .collect();
        if live.len() == selected.len() {
            live
        } else {
            Vec::new()
        }
    }

    /// Shows the LIVE VIDEO section if only Live Video elements are
    /// selected, and lists the devices again the first time it shows for
    /// a selection.
    pub(super) fn show_live_section(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let live = self.selected_live();
        ui.global::<Editor>().set_live_shown(!live.is_empty());
        if live.is_empty() {
            self.editor.inputs_listed.set(false);
            return;
        }
        self.fill_live_section(&live);
        if !self.editor.inputs_listed.replace(true) {
            list_inputs();
        }
    }

    /// The devices were listed: the menus show them.
    pub(in crate::controller) fn live_inputs_listed(&mut self, inputs: LiveInputs) {
        self.editor.live_inputs = inputs;
        let live = self.selected_live();
        if !live.is_empty() {
            self.fill_live_section(&live);
        }
    }

    /// Fills the menus and the volume for `live` (the first one's choices
    /// when several are selected: changing one sets them all).
    fn fill_live_section(&self, live: &[LiveVideoBox]) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let first = &live[0];
        let inputs = &self.editor.live_inputs;
        let (camera_names, cameras, camera_index) =
            choices(&inputs.cameras, first.camera.as_ref(), "None");
        let (sound_names, sounds, sound_index) =
            choices(&inputs.sounds, first.sound.as_ref(), "None");
        *self.editor.live_choices.borrow_mut() = LiveChoices { cameras, sounds };
        editor.set_live_camera_names(ModelRc::from(Rc::new(VecModel::from(camera_names))));
        editor.set_live_camera_index(camera_index as i32);
        editor.set_live_sound_names(ModelRc::from(Rc::new(VecModel::from(sound_names))));
        editor.set_live_sound_index(sound_index as i32);
        editor.set_live_volume(first.volume as f32);
    }

    /// Camera menu entry `index` was chosen: every selected Live Video
    /// element shows it.
    pub fn editor_set_live_camera(&mut self, index: i32) {
        let Some(camera) = choice(&self.editor.live_choices.borrow().cameras, index) else {
            return;
        };
        self.change_live(|live| live.camera = camera.clone());
    }

    /// Sound menu entry `index` was chosen: every selected Live Video
    /// element plays that input's sound (or none).
    pub fn editor_set_live_sound(&mut self, index: i32) {
        let Some(sound) = choice(&self.editor.live_choices.borrow().sounds, index) else {
            return;
        };
        self.change_live(|live| live.sound = sound.clone());
    }

    /// The Volume slider was let go: every selected Live Video element's
    /// sound plays at `volume` percent (50 as it comes in).
    pub fn editor_set_live_volume(&mut self, volume: i32) {
        let volume = volume.clamp(0, 100) as u32;
        self.change_live(|live| live.volume = volume);
    }

    /// Changes every selected Live Video element with `change`, and keeps
    /// the change (for undo, and for the output) if anything changed.
    fn change_live(&mut self, change: impl Fn(&mut LiveVideoBox)) {
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::LiveVideo(live)) = slide.elements.get_mut(index) {
                    let before = live.clone();
                    change(live);
                    changed |= *live != before;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_selection();
        }
        self.show_editor_toolbar();
    }
}

/// Lists the cameras and sound inputs on a background thread, then hands
/// them to the controller.
fn list_inputs() {
    let spawned = std::thread::Builder::new()
        .name("input-devices".into())
        .spawn(|| {
            let inputs = LiveInputs {
                cameras: media::video_inputs(),
                sounds: media::sound_inputs(),
            };
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|controller| controller.live_inputs_listed(inputs));
            });
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't list cameras and sound inputs");
    }
}

/// A menu's entries (`none` first, then each device, then `chosen` if it
/// isn't plugged in), what each chooses, and which entry is `chosen`.
fn choices(
    devices: &[InputDevice],
    chosen: Option<&InputDevice>,
    none: &str,
) -> (Vec<SharedString>, Vec<Option<InputDevice>>, usize) {
    let mut names: Vec<SharedString> = vec![none.into()];
    let mut entries: Vec<Option<InputDevice>> = vec![None];
    for device in devices {
        names.push(device.name.as_str().into());
        entries.push(Some(device.clone()));
    }
    let index = match chosen {
        None => 0,
        Some(chosen) => match devices.iter().position(|device| device.id == chosen.id) {
            Some(position) => position + 1,
            None => {
                names.push(format!("{} (Not Connected)", chosen.name).into());
                entries.push(Some(chosen.clone()));
                entries.len() - 1
            }
        },
    };
    (names, entries, index)
}

/// What menu entry `index` chooses; `None` if there is no such entry.
fn choice(entries: &[Option<InputDevice>], index: i32) -> Option<Option<InputDevice>> {
    entries.get(usize::try_from(index).ok()?).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str) -> InputDevice {
        InputDevice {
            id: id.into(),
            name: format!("Camera {id}"),
        }
    }

    #[test]
    fn menus_offer_none_then_the_devices() {
        let devices = [device("a"), device("b")];
        let (names, entries, index) = choices(&devices, Some(&device("b")), "None");
        assert_eq!(names, ["None", "Camera a", "Camera b"]);
        assert_eq!(index, 2);
        assert_eq!(entries[2], Some(device("b")));
        let (_, _, index) = choices(&devices, None, "None");
        assert_eq!(index, 0, "nothing chosen: None");
    }

    #[test]
    fn a_device_not_plugged_in_stays_in_its_menu() {
        let (names, entries, index) = choices(&[device("a")], Some(&device("gone")), "None");
        assert_eq!(names, ["None", "Camera a", "Camera gone (Not Connected)"]);
        assert_eq!(index, 2);
        assert_eq!(entries[index], Some(device("gone")));
        assert_eq!(choice(&entries, 0), Some(None));
        assert_eq!(choice(&entries, 7), None);
        assert_eq!(choice(&entries, -1), None);
    }
}
