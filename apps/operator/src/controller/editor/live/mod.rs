//! The editor's sections for a Live Input (ADR-0013): CONFIG
//! chooses what it takes in (nothing, Video, Audio or Display Capture);
//! then VIDEO (a camera and its brightness), AUDIO (a sound input and its
//! volume) or DISPLAY CAPTURE (a display, its brightness, and whether the
//! pointer shows).
//!
//! The lists of cameras and sound inputs take GStreamer a moment, so they
//! are made on a background thread each time a Live Input is selected, and
//! the menu fills in when they arrive. The displays are the ones the output
//! engine reports. A chosen source that isn't plugged in stays in its menu,
//! marked so. On a mirror, the devices and preview are the master's
//! (`mirroring::live_inputs`, ADR-0024).

pub(crate) mod inputs;
pub(crate) mod wave;

use super::super::Controller;
use crate::controller::editor::live::inputs::{
    LiveChoices, LiveInputs, choice, choices, list_inputs,
};
use crate::controller::editor::live::wave::{WAVE_HEIGHT, wave_path};
use crate::ui::Editor;
use model::{Element, InputDevice, LiveInputBox, LiveKind};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

impl Controller {
    /// "+ Add Element" → Live Input: a live input of no type yet, in the
    /// middle of the slide. CONFIG chooses its type.
    pub(crate) fn editor_add_live_input(&mut self) {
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
    pub(crate) fn show_live_section(&self) {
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
            // A mirror's Live Inputs play on the master: its devices count.
            if self.is_mirror() {
                self.ask_master_for_inputs();
            } else {
                list_inputs(|controller, inputs| controller.live_inputs_listed(inputs));
            }
        }
    }

    /// The devices were listed: the menu shows them.
    pub(crate) fn live_inputs_listed(&mut self, inputs: LiveInputs) {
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
    /// and the Edit or Overlays tab is open; stops it otherwise (ADR-0013).
    fn update_live_preview(&self, live: &[LiveInputBox]) {
        if self.is_mirror() {
            self.ask_master_for_preview(live);
            return;
        }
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
        let serial = self.clear_live_preview();
        let Some(source) = wanted else {
            return;
        };
        let started = media::LivePreview::start(source.clone(), move |event| {
            crate::controller::with_controller_later(move |controller| {
                controller.live_preview_event(serial, event)
            });
        });
        match started {
            Ok(preview) => *self.editor.live_preview.borrow_mut() = Some((source, preview)),
            Err(error) => tracing::warn!(%error, "couldn't start the live preview"),
        }
    }

    /// Stops the preview, and shows none until the next one's first
    /// picture or sound; gives the next one's serial.
    pub(crate) fn clear_live_preview(&self) -> u64 {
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
        serial
    }

    /// What the preview of `live` shows: its camera, display or sound
    /// input; `None` without a source (or a display that isn't connected).
    fn preview_source(&self, live: &LiveInputBox) -> Option<media::PreviewSource> {
        let source = live.source.as_ref()?;
        self.preview_source_for(live.kind, &source.id, live.show_pointer)
    }

    /// What previewing this computer's source `id` of `kind` shows, the
    /// pointer too if `pointer`.
    pub(crate) fn preview_source_for(
        &self,
        kind: LiveKind,
        id: &str,
        pointer: bool,
    ) -> Option<media::PreviewSource> {
        match kind {
            LiveKind::Video => Some(media::PreviewSource::Camera(id.to_owned())),
            LiveKind::Audio => Some(media::PreviewSource::Sound(id.to_owned())),
            LiveKind::Display => {
                let spot = self
                    .displays
                    .iter()
                    .find(|display| display.label == id)?
                    .capture?;
                Some(media::PreviewSource::Screen {
                    index: spot.index,
                    rect: (spot.x, spot.y, spot.width, spot.height),
                    pointer,
                })
            }
            LiveKind::None => None,
        }
    }

    /// The preview gave a picture or sound level (`serial`: which preview).
    pub(crate) fn live_preview_event(&mut self, serial: u64, event: media::LivePreviewEvent) {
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
        // The others see this person's slide only while Edit is open
        // (ADR-0024).
        self.holding_may_have_changed();
    }

    /// The connected displays, by label (what the output engine finds them
    /// by, and what they are called here); a mirror's are the master's.
    pub(crate) fn display_sources(&self) -> Vec<InputDevice> {
        if let Some(displays) = self.master_displays() {
            return displays
                .iter()
                .map(|display| display.device.clone())
                .collect();
        }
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

    /// True if OpenPresenter (the master's, on a mirror) outputs to the
    /// display labeled `label`.
    pub(crate) fn is_output_display(&self, label: &str) -> bool {
        if let Some(displays) = self.master_displays() {
            return displays
                .iter()
                .any(|display| display.output && display.device.id == label);
        }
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

#[cfg(test)]
#[path = "../../../../tests/unit/controller/editor/live.rs"]
mod tests;
