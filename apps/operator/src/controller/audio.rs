//! Settings → Audio (ADR-0046): which sound device slides play through
//! (**Audio Output**, used by the output engine) and which one the Playback
//! window's preview plays through (**Audio Monitoring**).
//!
//! Each is saved as the device's id, with its name for showing it while it
//! isn't plugged in ("Name (disconnected)"); an empty id is the computer's
//! default output. A chosen device that isn't plugged in plays nothing.

use super::Controller;
use protocol::Command;
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;

/// Settings keys: the Audio Output device's id and name.
const OUTPUT_SETTING: &str = "audio.output";
const OUTPUT_NAME_SETTING: &str = "audio.output.name";

/// Settings keys: the Audio Monitoring device's id and name.
const MONITOR_SETTING: &str = "audio.monitor";
const MONITOR_NAME_SETTING: &str = "audio.monitor.name";

/// What the first choice of each list says.
const DEFAULT_CHOICE: &str = "System Default";

/// The two lists as last shown: each entry's device id (`None` for the
/// default output), in the order of the dropdown.
#[derive(Default)]
pub(super) struct AudioChoices {
    output: Vec<Option<String>>,
    monitor: Vec<Option<String>>,
}

/// A saved device: its id and name.
type SavedDevice = Option<(String, String)>;

impl Controller {
    /// The device saved under `key` (and its name under `name_key`), or
    /// `None` for the default output.
    fn saved_device(&self, key: &str, name_key: &str) -> SavedDevice {
        let database = self.database()?;
        let id = database
            .setting(key)
            .ok()
            .flatten()
            .filter(|id| !id.is_empty())?;
        let name = database
            .setting(name_key)
            .ok()
            .flatten()
            .unwrap_or_else(|| id.clone());
        Some((id, name))
    }

    /// The Audio Monitoring device's id, for the Playback window (`None`:
    /// the default output).
    pub(super) fn monitoring_device(&self) -> Option<String> {
        self.saved_device(MONITOR_SETTING, MONITOR_NAME_SETTING)
            .map(|(id, _)| id)
    }

    /// Tells the output engine which device slides play through (after
    /// connecting, and when it changes).
    pub(super) fn send_audio_output(&self) {
        let device = self
            .saved_device(OUTPUT_SETTING, OUTPUT_NAME_SETTING)
            .map(|(id, _)| id);
        self.link.send(Command::SetAudioOutput { device });
    }

    /// The Audio page was opened: lists the devices in the background
    /// (it takes GStreamer a moment), then fills the dropdowns.
    pub fn show_audio_settings(&mut self) {
        // The saved choices show at once; the other devices follow.
        self.fill_audio_lists(&[]);
        let spawned = std::thread::Builder::new()
            .name("audio-devices".into())
            .spawn(|| {
                let devices = media::audio_devices();
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| controller.fill_audio_lists(&devices));
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't list sound devices");
        }
    }

    /// Fills both dropdowns: System Default, the devices, and a saved one
    /// that isn't plugged in.
    fn fill_audio_lists(&mut self, devices: &[media::AudioDevice]) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let output = self.saved_device(OUTPUT_SETTING, OUTPUT_NAME_SETTING);
        let monitor = self.saved_device(MONITOR_SETTING, MONITOR_NAME_SETTING);
        let (output_names, output_ids, output_index) = choices(devices, output.as_ref());
        let (monitor_names, monitor_ids, monitor_index) = choices(devices, monitor.as_ref());
        self.audio_choices = AudioChoices {
            output: output_ids,
            monitor: monitor_ids,
        };
        ui.set_audio_output_names(ModelRc::from(Rc::new(VecModel::from(output_names))));
        ui.set_audio_output_index(output_index as i32);
        ui.set_audio_monitor_names(ModelRc::from(Rc::new(VecModel::from(monitor_names))));
        ui.set_audio_monitor_index(monitor_index as i32);
    }

    /// Audio Output was changed to entry `index`: saved, and the output
    /// engine moves a playing video's sound there at once.
    pub fn set_audio_output(&mut self, index: i32, name: &str) {
        let Some(id) = choice_at(&self.audio_choices.output, index) else {
            return;
        };
        self.save_device(OUTPUT_SETTING, OUTPUT_NAME_SETTING, id, name);
        self.send_audio_output();
    }

    /// Audio Monitoring was changed to entry `index`: saved; the Playback
    /// window uses it from when it next opens.
    pub fn set_audio_monitor(&mut self, index: i32, name: &str) {
        let Some(id) = choice_at(&self.audio_choices.monitor, index) else {
            return;
        };
        self.save_device(MONITOR_SETTING, MONITOR_NAME_SETTING, id, name);
    }

    fn save_device(&self, key: &str, name_key: &str, id: Option<String>, name: &str) {
        let Some(database) = self.database() else {
            return;
        };
        // A disconnected device keeps its saved name.
        let name = name.strip_suffix(DISCONNECTED).unwrap_or(name);
        let saved = database
            .set_setting(key, id.as_deref().unwrap_or(""))
            .and_then(|()| database.set_setting(name_key, if id.is_some() { name } else { "" }));
        if let Err(error) = saved {
            tracing::warn!(%error, "couldn't save the sound device");
        }
    }
}

/// What a device that isn't plugged in is shown with.
const DISCONNECTED: &str = " (disconnected)";

/// A dropdown's names, the device id of each, and which one is chosen:
/// System Default, then `devices`, then the `saved` device if it isn't
/// plugged in.
fn choices(
    devices: &[media::AudioDevice],
    saved: Option<&(String, String)>,
) -> (Vec<SharedString>, Vec<Option<String>>, usize) {
    let mut names = vec![SharedString::from(DEFAULT_CHOICE)];
    let mut ids = vec![None];
    for device in devices {
        names.push(device.name.as_str().into());
        ids.push(Some(device.id.clone()));
    }
    let index = match saved {
        None => 0,
        Some((id, name)) => match ids.iter().position(|known| known.as_ref() == Some(id)) {
            Some(index) => index,
            None => {
                names.push(format!("{name}{DISCONNECTED}").into());
                ids.push(Some(id.clone()));
                ids.len() - 1
            }
        },
    };
    (names, ids, index)
}

/// The device id of entry `index`: `Some(None)` for System Default, `None`
/// if there is no such entry.
fn choice_at(ids: &[Option<String>], index: i32) -> Option<Option<String>> {
    usize::try_from(index)
        .ok()
        .and_then(|index| ids.get(index))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speakers() -> media::AudioDevice {
        media::AudioDevice {
            id: "BuiltInSpeakerDevice".into(),
            name: "MacBook Pro Speakers".into(),
        }
    }

    #[test]
    fn the_default_comes_first_and_is_chosen_when_nothing_is_saved() {
        let (names, ids, index) = choices(&[speakers()], None);
        assert_eq!(names, ["System Default", "MacBook Pro Speakers"]);
        assert_eq!(ids, [None, Some("BuiltInSpeakerDevice".into())]);
        assert_eq!(index, 0);
        assert_eq!(choice_at(&ids, 0), Some(None));
        assert_eq!(choice_at(&ids, 5), None);
    }

    #[test]
    fn a_saved_device_is_chosen_or_shown_as_disconnected() {
        let saved = ("BuiltInSpeakerDevice".to_string(), "Speakers".to_string());
        let (_, _, index) = choices(&[speakers()], Some(&saved));
        assert_eq!(index, 1);
        let mixer = ("usb-mixer".to_string(), "Sound Board".to_string());
        let (names, ids, index) = choices(&[speakers()], Some(&mixer));
        assert_eq!(names[index], "Sound Board (disconnected)");
        assert_eq!(ids[index], Some("usb-mixer".into()));
    }
}
