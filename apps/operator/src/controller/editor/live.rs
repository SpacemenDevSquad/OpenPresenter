//! The editor's sections for a Live Input (ADR-0073, ADR-0076): CONFIG
//! chooses what it takes in (nothing, Video, Audio or Display Capture);
//! then VIDEO (a camera and its brightness), AUDIO (a sound input and its
//! volume) or DISPLAY CAPTURE (a display, its brightness, and whether the
//! pointer shows).
//!
//! The lists of cameras and sound inputs take GStreamer a moment, so they
//! are made on a background thread each time a Live Input is selected, and
//! the menu fills in when they arrive. The displays are the ones the output
//! engine reports. A chosen source that isn't plugged in stays in its menu,
//! marked so.

use super::super::Controller;
use crate::Editor;
use model::{Element, InputDevice, LiveInputBox, LiveKind};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

/// The cameras and sound inputs plugged in, as last listed.
#[derive(Debug, Clone, Default)]
pub(in crate::controller) struct LiveInputs {
    pub(in crate::controller) cameras: Vec<InputDevice>,
    pub(in crate::controller) sounds: Vec<InputDevice>,
}

/// What each entry of the Source menu chooses: `None` first, then each
/// source.
#[derive(Debug, Clone, Default)]
pub(in crate::controller) struct LiveChoices {
    sources: Vec<Option<InputDevice>>,
}

impl Controller {
    /// "+ Add Element" → Live Input: a live input of no type yet, in the
    /// middle of the slide. CONFIG chooses its type.
    pub(super) fn editor_add_live_input(&mut self) {
        let live = LiveInputBox::new_on(self.editor_slide_size());
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(Element::LiveInput(live));
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The selected Live Inputs (all of the selection, or none).
    fn selected_live(&self) -> Vec<LiveInputBox> {
        let selected = self.selected_elements();
        let live: Vec<LiveInputBox> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::LiveInput(live) => Some(live.clone()),
                _ => None,
            })
            .collect();
        if live.len() == selected.len() {
            live
        } else {
            Vec::new()
        }
    }

    /// Shows the Live Input sections if only Live Inputs are selected, and
    /// lists the devices again the first time they show for a selection.
    pub(in crate::controller) fn show_live_section(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let live = self.selected_live();
        ui.global::<Editor>().set_live_shown(!live.is_empty());
        self.update_live_preview(&live);
        if live.is_empty() {
            self.editor.inputs_listed.set(false);
            return;
        }
        self.fill_live_section(&live);
        if !self.editor.inputs_listed.replace(true) {
            list_inputs();
        }
    }

    /// The devices were listed: the menu shows them.
    pub(in crate::controller) fn live_inputs_listed(&mut self, inputs: LiveInputs) {
        self.editor.live_inputs = inputs;
        let live = self.selected_live();
        if !live.is_empty() {
            self.fill_live_section(&live);
        }
    }

    /// Fills the sections for `live`: its type (-1 when the selected ones
    /// differ: then only CONFIG shows), and the first one's source and
    /// settings (changing one sets them all).
    fn fill_live_section(&self, live: &[LiveInputBox]) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let first = &live[0];
        let same_kind = live.iter().all(|other| other.kind == first.kind);
        editor.set_live_kind(if same_kind {
            first.kind.index() as i32
        } else {
            -1
        });
        let sources = match first.kind {
            LiveKind::Video => self.editor.live_inputs.cameras.clone(),
            LiveKind::Audio => self.editor.live_inputs.sounds.clone(),
            LiveKind::Display => self.display_sources(),
            LiveKind::None => Vec::new(),
        };
        let (names, entries, index) = choices(&sources, first.source.as_ref(), "None");
        // Displays OpenPresenter outputs to are marked: capturing one shows
        // the picture inside itself.
        let names: Vec<SharedString> = names
            .into_iter()
            .zip(&entries)
            .map(|(name, entry)| match entry {
                Some(source)
                    if first.kind == LiveKind::Display && self.is_output_display(&source.id) =>
                {
                    format!("{name} (Output)").into()
                }
                _ => name,
            })
            .collect();
        *self.editor.live_choices.borrow_mut() = LiveChoices { sources: entries };
        editor.set_live_source_names(ModelRc::from(Rc::new(VecModel::from(names))));
        editor.set_live_source_index(index as i32);
        editor.set_live_brightness(first.brightness as f32);
        editor.set_live_volume(first.volume as f32);
        editor.set_live_pointer(first.show_pointer);
    }

    /// Runs the preview of the one Live Input selected, if it has a source
    /// and the Edit or Overlays tab is open; stops it otherwise (ADR-0079).
    fn update_live_preview(&self, live: &[LiveInputBox]) {
        let wanted = match live {
            [one] if self.editor.editor_open.get() => self.preview_source(one),
            _ => None,
        };
        let current = self
            .editor
            .live_preview
            .borrow()
            .as_ref()
            .map(|(source, _)| source.clone());
        if current == wanted {
            return;
        }
        // The old one lets go of its source first.
        *self.editor.live_preview.borrow_mut() = None;
        let serial = self.editor.preview_serial.get() + 1;
        self.editor.preview_serial.set(serial);
        self.editor.wave.set((0.0, 0.0));
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_has_live_preview(false);
            editor.set_live_preview_missing(false);
            editor.set_live_wave(wave_path(0.0, 0.0, self.editor.wave_width.get()).into());
        }
        let Some(source) = wanted else {
            return;
        };
        let started = media::LivePreview::start(source.clone(), move |event| {
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|controller| controller.live_preview_event(serial, event));
            });
        });
        match started {
            Ok(preview) => *self.editor.live_preview.borrow_mut() = Some((source, preview)),
            Err(error) => tracing::warn!(%error, "couldn't start the live preview"),
        }
    }

    /// What the preview of `live` shows: its camera, display or sound
    /// input; `None` without a source (or a display that isn't connected).
    fn preview_source(&self, live: &LiveInputBox) -> Option<media::PreviewSource> {
        let source = live.source.as_ref()?;
        match live.kind {
            LiveKind::Video => Some(media::PreviewSource::Camera(source.id.clone())),
            LiveKind::Audio => Some(media::PreviewSource::Sound(source.id.clone())),
            LiveKind::Display => {
                let spot = self
                    .displays
                    .iter()
                    .find(|display| display.label == source.id)?
                    .capture?;
                Some(media::PreviewSource::Screen {
                    index: spot.index,
                    rect: (spot.x, spot.y, spot.width, spot.height),
                    pointer: live.show_pointer,
                })
            }
            LiveKind::None => None,
        }
    }

    /// The preview gave a picture or sound level (`serial`: which preview).
    pub(in crate::controller) fn live_preview_event(
        &mut self,
        serial: u64,
        event: media::LivePreviewEvent,
    ) {
        if serial != self.editor.preview_serial.get() {
            return;
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        match event {
            media::LivePreviewEvent::Picture {
                width,
                height,
                rgba,
            } => {
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &rgba, width, height,
                );
                editor.set_live_preview(slint::Image::from_rgba8(buffer));
                editor.set_live_preview_aspect(width as f32 / height.max(1) as f32);
                editor.set_has_live_preview(true);
            }
            media::LivePreviewEvent::Level(level) => {
                // As loud as it will play: scaled by the element's Volume
                // (50% as it comes in, 0% flat).
                let volume = self
                    .selected_live()
                    .first()
                    .map_or(1.0, |live| live.volume_factor() as f32);
                let level = (level * volume).min(1.0);
                // Up at once, down gently, so the wave reads as a level.
                let (shown, phase) = self.editor.wave.get();
                let shown = level.max(shown * 0.85);
                let phase = (phase + 0.35) % std::f32::consts::TAU;
                self.editor.wave.set((shown, phase));
                editor.set_live_wave(wave_path(shown, phase, self.editor.wave_width.get()).into());
                editor.set_has_live_preview(true);
            }
            media::LivePreviewEvent::Unavailable => {
                editor.set_has_live_preview(false);
                editor.set_live_preview_missing(true);
            }
        }
    }

    /// The sound preview's box is `width` x `height` pixels: the wave is
    /// drawn in its shape, so it fills it from side to side.
    pub fn editor_wave_box_resized(&mut self, width: f32, height: f32) {
        let width = WAVE_HEIGHT * width / height.max(1.0);
        self.editor.wave_width.set(width.max(WAVE_HEIGHT));
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_live_wave_width(self.editor.wave_width.get());
            let (shown, phase) = self.editor.wave.get();
            editor.set_live_wave(wave_path(shown, phase, self.editor.wave_width.get()).into());
        }
    }

    /// The Edit or Overlays tab opened (`true`) or closed: the preview runs
    /// only while one is open.
    pub fn editor_shown_changed(&mut self, open: bool) {
        self.editor.editor_open.set(open);
        self.show_live_section();
    }

    /// The connected displays, by label (what the output engine finds them
    /// by, and what they are called here).
    fn display_sources(&self) -> Vec<InputDevice> {
        self.displays
            .iter()
            .filter(|display| display.connected)
            // The display's own name, not the one given in Settings: what
            // is captured is the display itself, as the system calls it.
            .map(|display| InputDevice {
                id: display.label.clone(),
                name: display.label.clone(),
            })
            .collect()
    }

    /// True if OpenPresenter outputs to the display labeled `label`.
    fn is_output_display(&self, label: &str) -> bool {
        self.displays
            .iter()
            .any(|display| display.label == label && (display.added || display.has_output))
    }

    /// CONFIG → Input entry `index` was chosen (None, Video, Audio,
    /// Display Capture): every selected Live Input takes it in, with no
    /// source chosen yet (a camera can't be a display).
    pub fn editor_set_live_kind(&mut self, index: i32) {
        let Some(&kind) = usize::try_from(index)
            .ok()
            .and_then(|index| LiveKind::ALL.get(index))
        else {
            return;
        };
        self.change_live(|live| {
            if live.kind != kind {
                live.kind = kind;
                live.source = None;
            }
        });
    }

    /// Source menu entry `index` was chosen: every selected Live Input
    /// takes it in.
    pub fn editor_set_live_source(&mut self, index: i32) {
        let Some(source) = choice(&self.editor.live_choices.borrow().sources, index) else {
            return;
        };
        self.change_live(|live| live.source = source.clone());
    }

    /// The Brightness slider was let go: every selected Live Input's
    /// picture shows at `brightness` percent (50 as it comes in).
    pub fn editor_set_live_brightness(&mut self, brightness: i32) {
        let brightness = brightness.clamp(0, 100) as u32;
        self.change_live(|live| live.brightness = brightness);
    }

    /// The Volume slider was let go: every selected Live Input's sound
    /// plays at `volume` percent (50 as it comes in).
    pub fn editor_set_live_volume(&mut self, volume: i32) {
        let volume = volume.clamp(0, 100) as u32;
        self.change_live(|live| live.volume = volume);
    }

    /// Show Pointer was ticked or cleared: every selected display capture
    /// shows the mouse pointer or not.
    pub fn editor_set_live_pointer(&mut self, shown: bool) {
        self.change_live(|live| live.show_pointer = shown);
    }

    /// Changes every selected Live Input with `change`, and keeps the
    /// change (for undo, and for the output) if anything changed.
    fn change_live(&mut self, change: impl Fn(&mut LiveInputBox)) {
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::LiveInput(live)) = slide.elements.get_mut(index) {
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

/// How wide the sound preview's box is for its height, as last told.
const WAVE_HEIGHT: f32 = 40.0;

/// The sound preview's wave (ADR-0079), in a box `WAVE_HEIGHT` tall and
/// `width` wide (the box's own shape, so it fills it): flat in silence
/// (`level` 0.0), and the louder, the taller and tighter (`level` 1.0
/// nearly fills the box's height, with short waves), moved along by
/// `phase`.
fn wave_path(level: f32, phase: f32, width: f32) -> String {
    let middle = WAVE_HEIGHT / 2.0;
    let height = level * (middle - 2.0);
    // From one wave per 60 units down to one per 14.
    let wavelength = 60.0 - level * 46.0;
    let points = ((width / 2.0) as usize).clamp(24, 240);
    let mut path = String::new();
    for point in 0..=points {
        let x = width * point as f32 / points as f32;
        let angle = phase + x / wavelength * std::f32::consts::TAU;
        let y = middle - height * angle.sin();
        let step = if point == 0 { "M" } else { " L" };
        path.push_str(&format!("{step} {x:.1} {y:.1}"));
    }
    path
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

/// A menu's entries (`none` first, then each source, then `chosen` if it
/// isn't plugged in), what each chooses, and which entry is `chosen`.
fn choices(
    sources: &[InputDevice],
    chosen: Option<&InputDevice>,
    none: &str,
) -> (Vec<SharedString>, Vec<Option<InputDevice>>, usize) {
    let mut names: Vec<SharedString> = vec![none.into()];
    let mut entries: Vec<Option<InputDevice>> = vec![None];
    for source in sources {
        names.push(source.name.as_str().into());
        entries.push(Some(source.clone()));
    }
    let index = match chosen {
        None => 0,
        Some(chosen) => match sources.iter().position(|source| source.id == chosen.id) {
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
    fn menus_offer_none_then_the_sources() {
        let sources = [device("a"), device("b")];
        let (names, entries, index) = choices(&sources, Some(&device("b")), "None");
        assert_eq!(names, ["None", "Camera a", "Camera b"]);
        assert_eq!(index, 2);
        assert_eq!(entries[2], Some(device("b")));
        let (_, _, index) = choices(&sources, None, "None");
        assert_eq!(index, 0, "nothing chosen: None");
    }

    #[test]
    fn the_wave_is_flat_when_silent_and_taller_and_tighter_when_loud() {
        let heights = |path: &str| -> Vec<f32> {
            path.split(['M', 'L'])
                .filter_map(|point| point.split_whitespace().nth(1)?.parse().ok())
                .collect()
        };
        let silent = heights(&wave_path(0.0, 1.0, 260.0));
        assert!(silent.iter().all(|y| (*y - 20.0).abs() < 0.01), "flat");
        let loud = wave_path(1.0, 0.0, 260.0);
        let tallest = heights(&loud).into_iter().fold(20.0, f32::min);
        assert!(tallest < 3.0, "nearly the top: {tallest}");
        // It reaches both sides of the box.
        assert!(loud.starts_with("M 0.0 "));
        assert!(loud.contains(" L 260.0 "));
        // Louder: more waves across the same box.
        let crossings = |path: &str| {
            heights(path)
                .windows(2)
                .filter(|pair| (pair[0] - 20.0).signum() != (pair[1] - 20.0).signum())
                .count()
        };
        assert!(crossings(&loud) > crossings(&wave_path(0.2, 0.0, 260.0)));
    }

    #[test]
    fn a_source_not_plugged_in_stays_in_its_menu() {
        let (names, entries, index) = choices(&[device("a")], Some(&device("gone")), "None");
        assert_eq!(names, ["None", "Camera a", "Camera gone (Not Connected)"]);
        assert_eq!(index, 2);
        assert_eq!(entries[index], Some(device("gone")));
        assert_eq!(choice(&entries, 0), Some(None));
        assert_eq!(choice(&entries, 7), None);
        assert_eq!(choice(&entries, -1), None);
    }
}
