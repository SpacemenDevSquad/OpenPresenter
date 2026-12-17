//! The Playback window (ADR-0011): how a video plays, chosen
//! while watching it.
//!
//! The editor's VIDEO section → Playback… opens a separate window that
//! plays the selected video (with its sound, through
//! [`media::VideoPreview`]) at the video's volume (ADR-0011). A timebar
//! shows the whole video, with a bar at the start and the end: drag them or
//! type the times. **Skips** (red on the timebar) are parts left out: Add
//! Skip adds one at the play line, their bars can be dragged, and a
//! selected one's times typed or removed. The preview plays only what the
//! slide will: between the bars, without the skips (and loops there with
//! Loop ticked). Done saves the times, skips, Loop and volume on the video
//! element; Cancel or closing the window throws them away.
//!
//! The preview plays one part at a time, told where to stop; when a part
//! ends, the next starts (a short jump in the preview; on the output it is
//! seamless).
//!
//! While the window is open, its video's waiting copy is kept even if the
//! video finishes converting meanwhile (it is the file being previewed);
//! it is deleted when the window closes, unless the video is live then.

use super::Controller;
use super::editor::EditorPlace;
use crate::ui::{PlaybackWindow, SkipData};
use media::{PreviewEvent, PreviewFrame, VideoPreview};
use model::{Element, VideoSkip};
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, VecModel};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The shortest part (or skip) that can be chosen.
const MIN_LENGTH_MS: u64 = 100;

/// How long a new skip is, if there is room.
const SKIP_LENGTH_MS: u64 = 5000;

/// Closer than this to a part's end counts as at its end: Play goes on
/// from the next part.
const END_MARGIN_MS: u64 = 50;

/// The largest the preview's pictures are; the window shows them scaled.
const PREVIEW_SIZE: (u32, u32) = (960, 540);

/// The open Playback window.
pub(super) struct PlaybackSession {
    pub(super) window: PlaybackWindow,
    /// `None` if the video can't be played (its message is shown).
    preview: Option<VideoPreview>,
    /// Which video element it is for.
    place: EditorPlace,
    element: usize,
    media: model::MediaId,
    duration_ms: u64,
    start_ms: u64,
    end_ms: u64,
    /// In order, not overlapping.
    skips: Vec<VideoSkip>,
    selected_skip: Option<usize>,
    /// The timebar's skips, changed row by row so a dragged bar keeps its
    /// drag.
    skip_model: Rc<VecModel<SkipData>>,
    looping: bool,
    playing: bool,
    /// How loud, in percent: 50 as recorded (ADR-0011).
    volume: u32,
    /// Where the part playing now stops.
    stop_ms: u64,
    /// Tells this window's preview reports from an earlier window's.
    serial: u64,
}

impl PlaybackSession {
    /// Where the preview is, kept between the bars.
    fn position(&self) -> u64 {
        self.preview
            .as_ref()
            .and_then(VideoPreview::position_ms)
            .unwrap_or(self.start_ms)
            .clamp(self.start_ms, self.end_ms)
    }

    /// The parts that play: between the bars, without the skips.
    fn parts(&self) -> Vec<(u64, Option<u64>)> {
        model::play_parts(self.start_ms, Some(self.end_ms), &self.skips)
    }

    /// Plays from `from` to the end of its part; from the next part if
    /// `from` is skipped, or from the first if it is past them all. Returns
    /// false if nothing plays (all skipped, or no preview).
    fn play_from(&mut self, from: u64) -> bool {
        let parts = self.parts();
        let part = parts
            .iter()
            .copied()
            .find(|&(_, end)| end.is_none_or(|end| from + END_MARGIN_MS < end))
            .or_else(|| parts.first().copied());
        let (Some((start, end)), Some(preview)) = (part, &self.preview) else {
            return false;
        };
        let end = end.unwrap_or(self.end_ms);
        let from = if from < start || from + END_MARGIN_MS >= end {
            start
        } else {
            from
        };
        self.stop_ms = end;
        preview.seek(from, Some(end));
        preview.play();
        true
    }

    /// Jumps to `ms` (between the bars). While playing it carries on from
    /// there; while paused it shows that picture.
    fn jump(&mut self, ms: u64) {
        let ms = ms.clamp(self.start_ms, self.end_ms);
        if self.playing {
            self.play_from(ms);
        } else if let Some(preview) = &self.preview {
            preview.seek(ms, None);
        }
    }

    /// Shows the picture at `ms` while paused (a dragged bar); while
    /// playing, carries on, stopping where the parts now end.
    fn show_or_carry_on(&mut self, ms: u64) {
        if self.playing {
            let position = self.position();
            self.play_from(position);
        } else if let Some(preview) = &self.preview {
            preview.seek(ms, None);
        }
    }
}

impl Controller {
    /// VIDEO → Playback…: opens the Playback window for the selected video
    /// (or brings it to the front if it is already open).
    pub fn open_playback(&mut self) {
        if let Some(session) = &self.playback {
            let _ = session.window.show();
            return;
        }
        let [element] = self.editor.selected[..] else {
            return;
        };
        let Some((media_id, video)) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(element))
            .and_then(|element| Some((element.media()?.clone(), element.playback()?)))
        else {
            return;
        };
        let Some(place) = self.editor_place() else {
            return;
        };
        let stored = self
            .database()
            .and_then(|database| database.media(&media_id).ok().flatten());
        let window = match PlaybackWindow::new() {
            Ok(window) => window,
            Err(error) => {
                super::show_error("Couldn't open the Playback window", &error.to_string());
                return;
            }
        };
        window
            .global::<crate::ui::Theme>()
            .set_choice(self.ui_theme());
        self.playback_serial += 1;
        let serial = self.playback_serial;

        let file = stored.as_ref().and_then(|stored| {
            database::media_folder()
                .ok()
                .map(|folder| folder.join(&stored.file))
                .filter(|file| file.is_file())
        });
        let (width, height) = stored
            .as_ref()
            .map(|stored| preview_size(stored.width, stored.height))
            .unwrap_or(PREVIEW_SIZE);
        let preview = file.and_then(|file| {
            let monitoring = self.monitoring_device();
            match VideoPreview::open(
                &file,
                width,
                height,
                monitoring.as_deref(),
                reporter(serial),
            ) {
                Ok(preview) => Some(preview),
                Err(error) => {
                    tracing::warn!(%error, file = %file.display(), "couldn't preview the video");
                    None
                }
            }
        });
        let sound = matches!(
            self.editor_slide()
                .and_then(|slide| slide.elements.get(element)),
            Some(Element::Audio(_))
        );
        if preview.is_none() {
            window.set_message(
                match (stored.is_some(), sound) {
                    (true, false) => "This video can't be played here.".to_string(),
                    (true, true) => "This sound can't be played here.".to_string(),
                    (false, false) => "Video File Missing\nPlease add video".to_string(),
                    (false, true) => "Audio File Missing\nPlease add audio".to_string(),
                }
                .into(),
            );
        } else if sound {
            // No picture: its name, under a note (ADR-0012).
            let name = stored
                .as_ref()
                .map(|stored| stored.name.clone())
                .unwrap_or_default();
            window.set_message(format!("♪\n{name}").into());
        }
        // Without a known length, the times can still be typed: the
        // timebar then spans the trim itself.
        let duration_ms = stored
            .as_ref()
            .map(|stored| stored.duration_ms)
            .filter(|&duration| duration > 0)
            .unwrap_or_else(|| video.end_ms.unwrap_or(video.start_ms + MIN_LENGTH_MS));
        let start_ms = video
            .start_ms
            .min(duration_ms.saturating_sub(MIN_LENGTH_MS));
        let end_ms = video.end_ms.unwrap_or(duration_ms).clamp(
            start_ms + MIN_LENGTH_MS,
            duration_ms.max(start_ms + MIN_LENGTH_MS),
        );
        let mut skips = video.skips.clone();
        skips.sort_by_key(|skip| skip.start_ms);
        if let Some(preview) = &preview {
            // Show where it starts.
            preview.seek(start_ms, None);
            preview.set_volume(volume_factor(video.volume) * self.monitor_level());
        }
        let skip_model = Rc::new(VecModel::default());
        window.set_skips(ModelRc::from(skip_model.clone()));
        connect(&window);
        self.playback = Some(PlaybackSession {
            window,
            preview,
            place,
            element,
            media: media_id,
            duration_ms,
            start_ms,
            end_ms,
            skips,
            selected_skip: None,
            skip_model,
            looping: video.looping,
            playing: false,
            volume: video.volume.min(100),
            stop_ms: end_ms,
            serial,
        });
        self.show_playback(true);
        if let Some(session) = &self.playback
            && let Err(error) = session.window.show()
        {
            tracing::warn!(%error, "couldn't show the Playback window");
        }
    }

    /// The video whose waiting copy the Playback window is using, if open.
    pub(super) fn playback_held_video(&self) -> Option<&model::MediaId> {
        self.playback.as_ref().map(|session| &session.media)
    }

    /// Shows the times, skips, position and buttons; with `texts`, also
    /// rewrites the time fields.
    fn show_playback(&self, texts: bool) {
        let Some(session) = &self.playback else {
            return;
        };
        let window = &session.window;
        let position = session.position();
        window.set_duration(session.duration_ms as f32);
        window.set_position(position as f32);
        window.set_position_text(
            format!(
                "{} / {}",
                format_time(position),
                format_time(session.duration_ms)
            )
            .into(),
        );
        window.set_start(session.start_ms as f32);
        window.set_end(session.end_ms as f32);
        window.set_playing(session.playing);
        window.set_volume(session.volume as f32);
        window.set_looping(session.looping);
        let rows: Vec<SkipData> = session
            .skips
            .iter()
            .map(|skip| SkipData {
                start: skip.start_ms as f32,
                end: skip.end_ms as f32,
            })
            .collect();
        let model = &session.skip_model;
        if model.row_count() == rows.len() {
            for (index, row) in rows.into_iter().enumerate() {
                if model.row_data(index).as_ref() != Some(&row) {
                    model.set_row_data(index, row);
                }
            }
        } else {
            model.set_vec(rows);
        }
        window.set_selected_skip(session.selected_skip.map_or(-1, |index| index as i32));
        if texts {
            window.set_start_text(format_time(session.start_ms).into());
            window.set_end_text(format_time(session.end_ms).into());
            if let Some(skip) = session
                .selected_skip
                .and_then(|index| session.skips.get(index))
            {
                window.set_skip_start_text(format_time(skip.start_ms).into());
                window.set_skip_end_text(format_time(skip.end_ms).into());
            }
        }
    }

    /// A picture from the preview.
    fn playback_frame(&mut self, serial: u64, frame: PreviewFrame) {
        let Some(session) = self
            .playback
            .as_ref()
            .filter(|session| session.serial == serial)
        else {
            return;
        };
        let buffer = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
            &frame.rgba,
            frame.width,
            frame.height,
        );
        session.window.set_frame(slint::Image::from_rgba8(buffer));
    }

    /// The preview reached the end of a part: the next part plays; after
    /// the last, it loops with Loop ticked, else stops. Or it failed.
    fn playback_stopped(&mut self, serial: u64, failed: Option<String>) {
        let Some(session) = self
            .playback
            .as_mut()
            .filter(|session| session.serial == serial)
        else {
            return;
        };
        let carried_on = match failed {
            None if session.playing => {
                let next = session
                    .parts()
                    .into_iter()
                    .find(|&(start, _)| start >= session.stop_ms);
                match next {
                    Some((start, _)) => session.play_from(start),
                    None if session.looping => session.play_from(session.start_ms),
                    None => false,
                }
            }
            None => false,
            Some(reason) => {
                tracing::warn!(reason, "the video preview failed");
                session.preview = None;
                session
                    .window
                    .set_message("This video can't be played here.".into());
                false
            }
        };
        if !carried_on {
            session.playing = false;
            if let Some(preview) = &session.preview {
                preview.pause();
            }
        }
        self.show_playback(false);
    }

    /// Play or Pause. Playing at the end bar starts again at the start bar.
    pub fn playback_play_pause(&mut self) {
        let Some(session) = &mut self.playback else {
            return;
        };
        if session.playing {
            if let Some(preview) = &session.preview {
                preview.pause();
            }
            session.playing = false;
        } else {
            let position = session.position();
            let from = if position + END_MARGIN_MS >= session.end_ms {
                session.start_ms
            } else {
                position
            };
            session.playing = session.play_from(from);
        }
        self.show_playback(false);
    }

    /// The volume slider (ADR-0011): `volume` percent, 50 as recorded.
    /// Heard at once in the preview; saved with Done.
    pub fn playback_set_volume(&mut self, volume: i32) {
        let level = self.monitor_level();
        let Some(session) = &mut self.playback else {
            return;
        };
        session.volume = volume.clamp(0, 100) as u32;
        if let Some(preview) = &session.preview {
            preview.set_volume(volume_factor(session.volume) * level);
        }
    }

    /// Audio Monitoring's volume changed (ADR-0012): an open preview plays
    /// at it at once.
    pub(super) fn playback_monitor_level_changed(&mut self) {
        let level = self.monitor_level();
        if let Some(session) = &self.playback
            && let Some(preview) = &session.preview
        {
            preview.set_volume(volume_factor(session.volume) * level);
        }
    }

    /// The Loop box.
    pub fn playback_set_looping(&mut self, looping: bool) {
        if let Some(session) = &mut self.playback {
            session.looping = looping;
        }
        self.show_playback(false);
    }

    /// While playing: moves the line on the timebar.
    pub fn playback_tick(&mut self) {
        self.show_playback(false);
    }

    /// A click or drag on the timebar: jumps there (kept between the
    /// bars), and unselects the skip.
    pub fn playback_seek(&mut self, ms: f32) {
        if let Some(session) = &mut self.playback {
            session.selected_skip = None;
            session.jump(ms.max(0.0) as u64);
        }
        self.show_playback(false);
    }

    /// The start bar was dragged (`ms`) or the start time typed: moves the
    /// start, never past the end. It plays (or shows) from there.
    pub fn playback_set_start(&mut self, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        session.start_ms = (ms.max(0.0) as u64).min(session.end_ms.saturating_sub(MIN_LENGTH_MS));
        let start = session.start_ms;
        session.jump(start);
        self.show_playback(true);
    }

    /// The end bar was dragged (`ms`) or the end time typed: moves the
    /// end, never before the start or past the video's end. Paused, it
    /// shows that picture; playing, it carries on and now stops there.
    pub fn playback_set_end(&mut self, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        session.end_ms = (ms.max(0.0) as u64).clamp(
            session.start_ms + MIN_LENGTH_MS,
            session.duration_ms.max(session.start_ms + MIN_LENGTH_MS),
        );
        let end = session.end_ms;
        session.show_or_carry_on(end);
        self.show_playback(true);
    }

    /// The start time was typed in. Something that isn't a time puts the
    /// old one back.
    pub fn playback_set_start_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.playback_set_start(ms as f32),
            None => self.show_playback(true),
        }
    }

    /// The end time was typed in.
    pub fn playback_set_end_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.playback_set_end(ms as f32),
            None => self.show_playback(true),
        }
    }

    /// Add Skip (ADR-0011): a 5-second skip from the play line (shorter if
    /// another skip or the end bar comes first), selected. On a skip,
    /// selects that one instead.
    pub fn playback_add_skip(&mut self) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let at = session
            .position()
            .min(session.end_ms.saturating_sub(MIN_LENGTH_MS));
        if let Some(index) = session
            .skips
            .iter()
            .position(|skip| skip.start_ms <= at && at < skip.end_ms)
        {
            session.selected_skip = Some(index);
        } else {
            let limit = session
                .skips
                .iter()
                .map(|skip| skip.start_ms)
                .filter(|&start| start > at)
                .min()
                .unwrap_or(session.end_ms)
                .min(session.end_ms);
            let end = (at + SKIP_LENGTH_MS).min(limit);
            if end >= at + MIN_LENGTH_MS {
                session.skips.push(VideoSkip {
                    start_ms: at,
                    end_ms: end,
                });
                session.skips.sort_by_key(|skip| skip.start_ms);
                session.selected_skip = session.skips.iter().position(|skip| skip.start_ms == at);
                session.show_or_carry_on(at);
            }
        }
        self.show_playback(true);
    }

    /// Remove Skip, or Delete: removes the selected skip.
    pub fn playback_remove_skip(&mut self) {
        let Some(session) = &mut self.playback else {
            return;
        };
        if let Some(index) = session.selected_skip.take()
            && index < session.skips.len()
        {
            session.skips.remove(index);
            let position = session.position();
            session.show_or_carry_on(position);
        }
        self.show_playback(true);
    }

    /// A skip was clicked (`index`; -1 for none).
    pub fn playback_select_skip(&mut self, index: i32) {
        if let Some(session) = &mut self.playback {
            session.selected_skip = usize::try_from(index)
                .ok()
                .filter(|&index| index < session.skips.len());
        }
        self.show_playback(true);
    }

    /// Skip `index`'s start bar was dragged (`ms`) or its time typed:
    /// moves it, never over the skip before it or past its own end.
    pub fn playback_set_skip_start(&mut self, index: i32, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|&index| index < session.skips.len())
        else {
            return;
        };
        let lower = index
            .checked_sub(1)
            .map_or(0, |before| session.skips[before].end_ms);
        let upper = session.skips[index]
            .end_ms
            .saturating_sub(MIN_LENGTH_MS)
            .max(lower);
        let start = (ms.max(0.0) as u64).clamp(lower, upper);
        session.skips[index].start_ms = start;
        session.selected_skip = Some(index);
        session.show_or_carry_on(start);
        self.show_playback(true);
    }

    /// Skip `index`'s end bar was dragged (`ms`) or its time typed: moves
    /// it, never before its own start or over the skip after it.
    pub fn playback_set_skip_end(&mut self, index: i32, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|&index| index < session.skips.len())
        else {
            return;
        };
        let lower = session.skips[index].start_ms + MIN_LENGTH_MS;
        let upper = session
            .skips
            .get(index + 1)
            .map_or(session.duration_ms, |after| after.start_ms)
            .max(lower);
        let end = (ms.max(0.0) as u64).clamp(lower, upper);
        session.skips[index].end_ms = end;
        session.selected_skip = Some(index);
        session.show_or_carry_on(end);
        self.show_playback(true);
    }

    /// The selected skip's start time was typed in.
    pub fn playback_set_skip_start_text(&mut self, text: &str) {
        let selected = self.selected_skip();
        match (parse_time(text), selected) {
            (Some(ms), Some(index)) => self.playback_set_skip_start(index, ms as f32),
            _ => self.show_playback(true),
        }
    }

    /// The selected skip's end time was typed in.
    pub fn playback_set_skip_end_text(&mut self, text: &str) {
        let selected = self.selected_skip();
        match (parse_time(text), selected) {
            (Some(ms), Some(index)) => self.playback_set_skip_end(index, ms as f32),
            _ => self.show_playback(true),
        }
    }

    fn selected_skip(&self) -> Option<i32> {
        self.playback
            .as_ref()?
            .selected_skip
            .and_then(|index| i32::try_from(index).ok())
    }

    /// Done (`apply`), Cancel or the window's close button: closes the
    /// window, saving the times, skips, Loop and volume with Done. Its video's
    /// waiting copy is deleted now if it was converted meanwhile and isn't
    /// live.
    pub fn playback_close(&mut self, apply: bool) {
        if apply {
            self.apply_typed_times();
        }
        let Some(session) = self.playback.take() else {
            return;
        };
        let _ = session.window.hide();
        if apply {
            // The whole video: no end, so a longer converted file or a
            // rounding difference never cuts it short.
            let end_ms = (session.end_ms < session.duration_ms).then_some(session.end_ms);
            let found = self.editor_change_media(
                &session.place,
                session.element,
                &session.media,
                |element| {
                    element.set_playback(model::Playback {
                        start_ms: session.start_ms,
                        end_ms,
                        skips: session.skips.clone(),
                        looping: session.looping,
                        volume: session.volume,
                    });
                },
            );
            if !found {
                super::show_error(
                    "Couldn't change the video",
                    "The video was removed or its slide isn't being edited anymore.",
                );
            }
        }
        // Dropped once this callback has returned: the window can't be
        // dropped from inside its own callback.
        slint::Timer::single_shot(std::time::Duration::ZERO, move || drop(session));
        self.delete_old_copies();
    }

    /// Times typed but not yet entered count too (Done was clicked while
    /// typing).
    fn apply_typed_times(&mut self) {
        let Some(session) = &self.playback else {
            return;
        };
        let window = &session.window;
        let typed = |text: slint::SharedString, ms: u64| {
            (text != format_time(ms)).then(|| text.to_string())
        };
        let start = typed(window.get_start_text(), session.start_ms);
        let end = typed(window.get_end_text(), session.end_ms);
        let skip = session
            .selected_skip
            .and_then(|index| session.skips.get(index))
            .copied();
        let skip_start = skip.and_then(|skip| typed(window.get_skip_start_text(), skip.start_ms));
        let skip_end = skip.and_then(|skip| typed(window.get_skip_end_text(), skip.end_ms));
        if let Some(text) = start {
            self.playback_set_start_text(&text);
        }
        if let Some(text) = end {
            self.playback_set_end_text(&text);
        }
        if let Some(text) = skip_start {
            self.playback_set_skip_start_text(&text);
        }
        if let Some(text) = skip_end {
            self.playback_set_skip_end_text(&text);
        }
    }
}

/// Connects the window's buttons, timebar and fields. The controller may be
/// busy when the window reports (for example while it hides the window), so
/// reports then are dropped.
fn connect(window: &PlaybackWindow) {
    use crate::try_with_controller as with;
    window.on_play_pause(|| {
        with(|c| c.playback_play_pause());
    });
    window.on_set_volume(|volume| {
        with(|c| c.playback_set_volume(volume));
    });
    window.on_set_looping(|looping| {
        with(|c| c.playback_set_looping(looping));
    });
    window.on_tick(|| {
        with(|c| c.playback_tick());
    });
    window.on_seek(|ms| {
        with(|c| c.playback_seek(ms));
    });
    window.on_set_start(|ms| {
        with(|c| c.playback_set_start(ms));
    });
    window.on_set_end(|ms| {
        with(|c| c.playback_set_end(ms));
    });
    window.on_set_start_text(|text: slint::SharedString| {
        with(|c| c.playback_set_start_text(&text));
    });
    window.on_set_end_text(|text: slint::SharedString| {
        with(|c| c.playback_set_end_text(&text));
    });
    window.on_add_skip(|| {
        with(|c| c.playback_add_skip());
    });
    window.on_remove_skip(|| {
        with(|c| c.playback_remove_skip());
    });
    window.on_select_skip(|index| {
        with(|c| c.playback_select_skip(index));
    });
    window.on_set_skip_start(|index, ms| {
        with(|c| c.playback_set_skip_start(index, ms));
    });
    window.on_set_skip_end(|index, ms| {
        with(|c| c.playback_set_skip_end(index, ms));
    });
    window.on_set_skip_start_text(|text: slint::SharedString| {
        with(|c| c.playback_set_skip_start_text(&text));
    });
    window.on_set_skip_end_text(|text: slint::SharedString| {
        with(|c| c.playback_set_skip_end_text(&text));
    });
    window.on_done(|| close_soon(true));
    window.on_cancel(|| close_soon(false));
    window.window().on_close_requested(|| {
        close_soon(false);
        slint::CloseRequestResponse::HideWindow
    });
}

/// Closes the window once the event loop is free again.
fn close_soon(apply: bool) {
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        crate::with_controller(|c| c.playback_close(apply));
    });
}

/// Hands the preview's reports to the controller, on the UI thread. Only
/// the newest picture is kept: if the window is busy, older ones are
/// skipped instead of queued.
fn reporter(serial: u64) -> impl Fn(PreviewEvent) + Send + Sync + 'static {
    let latest: Arc<Mutex<Option<PreviewFrame>>> = Arc::default();
    let pending = Arc::new(AtomicBool::new(false));
    move |event| match event {
        PreviewEvent::Frame(frame) => {
            if let Ok(mut latest) = latest.lock() {
                *latest = Some(frame);
            }
            if pending.swap(true, Ordering::AcqRel) {
                return;
            }
            let (latest, pending) = (latest.clone(), pending.clone());
            let _ = slint::invoke_from_event_loop(move || {
                pending.store(false, Ordering::Release);
                let frame = latest.lock().ok().and_then(|mut latest| latest.take());
                if let Some(frame) = frame {
                    crate::try_with_controller(|c| c.playback_frame(serial, frame));
                }
            });
        }
        PreviewEvent::Ended => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|c| c.playback_stopped(serial, None));
            });
        }
        PreviewEvent::Failed(reason) => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|c| c.playback_stopped(serial, Some(reason)));
            });
        }
    }
}

/// How much the sound is multiplied by at `volume` percent, as on the
/// output ([`model::VideoBox::volume_factor`]).
fn volume_factor(volume: u32) -> f64 {
    f64::from(volume.min(100)) / f64::from(model::VideoBox::NATURAL_VOLUME)
}

/// The preview's picture size for a `width` x `height` video: its shape,
/// no larger than [`PREVIEW_SIZE`] (and never enlarged), in even pixels.
fn preview_size(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return PREVIEW_SIZE;
    }
    let scale = (PREVIEW_SIZE.0 as f64 / width as f64)
        .min(PREVIEW_SIZE.1 as f64 / height as f64)
        .min(1.0);
    let even = |size: f64| ((size / 2.0).round() as u32).max(1) * 2;
    (even(width as f64 * scale), even(height as f64 * scale))
}

/// `ms` as a time with hundredths: `1:23.45`, or `1:02:03.45` from an
/// hour.
pub(super) fn format_time(ms: u64) -> String {
    let hundredths = (ms + 5) / 10;
    let (hours, minutes) = (hundredths / 360_000, hundredths / 6_000 % 60);
    let (seconds, rest) = (hundredths / 100 % 60, hundredths % 100);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{rest:02}")
    } else {
        format!("{minutes}:{seconds:02}.{rest:02}")
    }
}

/// A typed time, in milliseconds: `83.4`, `1:23.45` or `1:02:03.45`.
pub(super) fn parse_time(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let (whole, last) = parts.split_at(parts.len() - 1);
    let seconds: f64 = last[0].trim().parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    let mut total = 0u64;
    for part in whole {
        total = total * 60 + part.trim().parse::<u64>().ok()?;
    }
    Some(total * 60_000 + (seconds * 1000.0).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_show_hundredths() {
        assert_eq!(format_time(0), "0:00.00");
        assert_eq!(format_time(83_456), "1:23.46");
        assert_eq!(format_time(3_723_450), "1:02:03.45");
        assert_eq!(format_time(59_999), "1:00.00", "rounds up into a minute");
    }

    #[test]
    fn typed_times_are_read() {
        assert_eq!(parse_time("83.4"), Some(83_400));
        assert_eq!(parse_time(" 1:23.45 "), Some(83_450));
        assert_eq!(parse_time("1:02:03.45"), Some(3_723_450));
        assert_eq!(parse_time("0:05"), Some(5_000));
        for wrong in ["", "abc", "-1", "1:2:3:4", "1:x", "inf"] {
            assert_eq!(parse_time(wrong), None, "{wrong:?}");
        }
        for ms in [0, 1_230, 83_450, 3_723_450] {
            assert_eq!(parse_time(&format_time(ms)), Some(ms), "round trip");
        }
    }

    #[test]
    fn previews_keep_the_shape_and_never_grow() {
        assert_eq!(preview_size(3840, 2160), (960, 540));
        assert_eq!(preview_size(1080, 1920), (304, 540));
        assert_eq!(preview_size(640, 360), (640, 360));
        assert_eq!(preview_size(0, 0), PREVIEW_SIZE);
    }
}
