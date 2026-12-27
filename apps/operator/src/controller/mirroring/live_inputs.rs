//! Live Inputs while mirroring (ADR-0024). A mirror's Live Input plays on
//! the master, so it chooses from the master's cameras, sound inputs and
//! displays, and its preview is the master's: the master opens the source
//! and sends a small JPEG a few times a second, and the sound's level. It
//! is only to check what is coming in, so it is kept light.

use super::wire::{MasterDisplay, MasterInputs, PreviewFrame, PreviewWish, ToMaster, ToMirror};
use crate::controller::editor::live::inputs::{LiveInputs, list_inputs};
use crate::controller::{Controller, with_controller_later};
use model::{LiveInputBox, LiveKind};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often a picture is sent: 5 a second.
const PICTURE_GAP: Duration = Duration::from_millis(200);
/// How often the sound's level is sent.
const LEVEL_GAP: Duration = Duration::from_millis(100);
/// The pictures' JPEG quality, out of 100.
const JPEG_QUALITY: u8 = 70;

/// A preview the master runs for a mirror.
pub(crate) struct MirrorPreview {
    /// The mirror's number for it.
    number: u64,
    /// Stops when dropped.
    _preview: media::LivePreview,
}

/// Lets through a picture every [`PICTURE_GAP`], and every [`LEVEL_GAP`]
/// the loudest level since the last one.
#[derive(Debug, Default)]
pub(super) struct PreviewPacer {
    last_picture: Option<Instant>,
    last_level: Option<Instant>,
    loudest: f32,
}

impl PreviewPacer {
    /// True if a picture that came `now` is sent.
    pub(super) fn picture_due(&mut self, now: Instant) -> bool {
        if self
            .last_picture
            .is_some_and(|last| now.duration_since(last) < PICTURE_GAP)
        {
            return false;
        }
        self.last_picture = Some(now);
        true
    }

    /// The level to send (0 to 255) for one that came `now`, if one is due.
    pub(super) fn level(&mut self, level: f32, now: Instant) -> Option<u8> {
        self.loudest = self.loudest.max(level);
        if self
            .last_level
            .is_some_and(|last| now.duration_since(last) < LEVEL_GAP)
        {
            return None;
        }
        self.last_level = Some(now);
        let sent = (self.loudest.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.loudest = 0.0;
        Some(sent)
    }
}

/// A `width` x `height` RGBA picture as a JPEG.
pub(super) fn jpeg_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    // The encoder panics on bytes of the wrong length.
    if rgba.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return None;
    }
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .inspect_err(|error| tracing::warn!(%error, "couldn't make a preview picture"))
        .ok()?;
    Some(jpeg)
}

/// A JPEG's width, height and RGBA bytes.
pub(super) fn rgba_from_jpeg(jpeg: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let picture = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .inspect_err(|error| tracing::warn!(%error, "couldn't read a preview picture"))
        .ok()?
        .into_rgba8();
    Some((picture.width(), picture.height(), picture.into_raw()))
}

/// What of `event` is sent to the mirror, if anything, as `pacer` allows.
fn paced_frame(
    pacer: &Mutex<PreviewPacer>,
    event: media::LivePreviewEvent,
) -> Option<PreviewFrame> {
    let now = Instant::now();
    match event {
        media::LivePreviewEvent::Picture {
            width,
            height,
            rgba,
        } => {
            if !pacer.lock().ok()?.picture_due(now) {
                return None;
            }
            jpeg_from_rgba(width, height, &rgba).map(PreviewFrame::Picture)
        }
        media::LivePreviewEvent::Level(level) => pacer
            .lock()
            .ok()?
            .level(level, now)
            .map(PreviewFrame::Level),
        media::LivePreviewEvent::Unavailable => Some(PreviewFrame::Unavailable),
    }
}

impl Controller {
    /// A mirror asked for the master's devices: they are listed, then sent.
    pub(super) fn list_inputs_for(&self, connection: u64) {
        list_inputs(move |controller, inputs| controller.send_inputs(connection, inputs));
    }

    fn send_inputs(&self, connection: u64, inputs: LiveInputs) {
        let displays = self
            .display_sources()
            .into_iter()
            .map(|device| MasterDisplay {
                output: self.is_output_display(&device.id),
                device,
            })
            .collect();
        let message = ToMirror::Inputs(MasterInputs {
            cameras: inputs.cameras,
            sounds: inputs.sounds,
            displays,
        });
        if let Some(bytes) = super::wire::encode(&message) {
            self.send_to_mirror(connection, bytes);
        }
    }

    /// A mirror wants a preview of one of the master's sources, numbered
    /// `number` (`None`: no preview).
    pub(super) fn mirror_wants_preview(
        &mut self,
        connection: u64,
        number: u64,
        wish: Option<PreviewWish>,
    ) {
        self.mirroring.hosting.previews.remove(&connection);
        let Some(wish) = wish else {
            return;
        };
        let Some(source) = self.preview_source_for(wish.kind, &wish.id, wish.pointer) else {
            self.send_preview_frame(connection, number, PreviewFrame::Unavailable);
            return;
        };
        let pacer = Mutex::new(PreviewPacer::default());
        let started = media::LivePreview::start(source, move |event| {
            if let Some(frame) = paced_frame(&pacer, event) {
                with_controller_later(move |controller| {
                    if controller
                        .mirroring
                        .hosting
                        .previews
                        .get(&connection)
                        .is_some_and(|preview| preview.number == number)
                    {
                        controller.send_preview_frame(connection, number, frame);
                    }
                });
            }
        });
        match started {
            Ok(preview) => {
                self.mirroring.hosting.previews.insert(
                    connection,
                    MirrorPreview {
                        number,
                        _preview: preview,
                    },
                );
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't start a mirror's live preview");
                self.send_preview_frame(connection, number, PreviewFrame::Unavailable);
            }
        }
    }

    fn send_preview_frame(&self, connection: u64, number: u64, frame: PreviewFrame) {
        if let Some(bytes) = super::wire::encode(&ToMirror::Preview { number, frame }) {
            self.send_to_mirror(connection, bytes);
        }
    }

    /// The master's displays, on a mirror.
    pub(crate) fn master_displays(&self) -> Option<&[MasterDisplay]> {
        self.mirroring
            .joined
            .as_ref()
            .filter(|joined| joined.welcomed())
            .map(|joined| joined.displays.as_slice())
    }

    /// A mirror's Live Input needs the master's devices.
    pub(crate) fn ask_master_for_inputs(&self) {
        if let Some(joined) = &self.mirroring.joined {
            joined.send(&ToMaster::ListInputs);
        }
    }

    /// The master's devices came: the Source menu shows them.
    pub(super) fn master_inputs(&mut self, inputs: MasterInputs) {
        let Some(joined) = &mut self.mirroring.joined else {
            return;
        };
        joined.displays = inputs.displays;
        self.live_inputs_listed(LiveInputs {
            cameras: inputs.cameras,
            sounds: inputs.sounds,
        });
    }

    /// Asks the master to preview the one Live Input selected, if it has
    /// a source and Edit is open, or to stop.
    pub(crate) fn ask_master_for_preview(&self, live: &[LiveInputBox]) {
        let Some(joined) = &self.mirroring.joined else {
            return;
        };
        let wish = match live {
            [one] if self.editor.editor_open.get() && one.kind != LiveKind::None => {
                one.source.as_ref().map(|source| PreviewWish {
                    kind: one.kind,
                    id: source.id.clone(),
                    pointer: one.show_pointer,
                })
            }
            _ => None,
        };
        let asked = joined
            .preview
            .borrow()
            .as_ref()
            .map(|(_, wish)| wish.clone());
        if asked == wish {
            return;
        }
        let number = self.clear_live_preview();
        joined.send(&ToMaster::Preview {
            number,
            wish: wish.clone(),
        });
        *joined.preview.borrow_mut() = wish.map(|wish| (number, wish));
    }

    /// A moment of the master's preview came.
    pub(super) fn master_preview(&mut self, number: u64, frame: PreviewFrame) {
        let event = match frame {
            PreviewFrame::Picture(jpeg) => {
                // Read off the window's thread.
                let spawned = std::thread::Builder::new()
                    .name("preview-picture".into())
                    .spawn(move || {
                        let Some((width, height, rgba)) = rgba_from_jpeg(&jpeg) else {
                            return;
                        };
                        let event = media::LivePreviewEvent::Picture {
                            width,
                            height,
                            rgba,
                        };
                        with_controller_later(move |controller| {
                            controller.live_preview_event(number, event)
                        });
                    });
                if let Err(error) = spawned {
                    tracing::warn!(%error, "couldn't read a preview picture");
                }
                return;
            }
            PreviewFrame::Level(level) => media::LivePreviewEvent::Level(f32::from(level) / 255.0),
            PreviewFrame::Unavailable => media::LivePreviewEvent::Unavailable,
        };
        self.live_preview_event(number, event);
    }

    /// Mirroring began or ended: the devices are listed again, from the
    /// right computer, and the preview starts over.
    pub(super) fn forget_inputs(&mut self) {
        self.editor.live_inputs = LiveInputs::default();
        self.editor.inputs_listed.set(false);
        if let Some(joined) = &self.mirroring.joined {
            joined.preview.borrow_mut().take();
        }
        self.clear_live_preview();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/live_inputs.rs"]
mod tests;
