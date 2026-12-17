//! Playing, seeking and the volume.

use crate::controller::Controller;
use crate::controller::media::playback::session::END_MARGIN_MS;
use crate::controller::media::playback::times::format_time;
use crate::ui::SkipData;
use media::PreviewFrame;
use slint::{Model, SharedPixelBuffer};

/// The largest the preview's pictures are; the window shows them scaled.
pub(crate) const PREVIEW_SIZE: (u32, u32) = (960, 540);

impl Controller {
    /// The video whose waiting copy the Playback window is using, if open.
    pub(crate) fn playback_held_video(&self) -> Option<&model::MediaId> {
        self.playback.as_ref().map(|session| &session.media)
    }

    /// Shows the times, skips, position and buttons; with `texts`, also
    /// rewrites the time fields.
    pub(crate) fn show_playback(&self, texts: bool) {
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
    pub(crate) fn playback_frame(&mut self, serial: u64, frame: PreviewFrame) {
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
    pub(crate) fn playback_stopped(&mut self, serial: u64, failed: Option<String>) {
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
    pub(crate) fn playback_monitor_level_changed(&mut self) {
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
}

/// How much the sound is multiplied by at `volume` percent, as on the
/// output ([`model::VideoBox::volume_factor`]).
pub(crate) fn volume_factor(volume: u32) -> f64 {
    f64::from(volume.min(100)) / f64::from(model::VideoBox::NATURAL_VOLUME)
}

/// The preview's picture size for a `width` x `height` video: its shape,
/// no larger than [`PREVIEW_SIZE`] (and never enlarged), in even pixels.
pub(crate) fn preview_size(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return PREVIEW_SIZE;
    }
    let scale = (PREVIEW_SIZE.0 as f64 / width as f64)
        .min(PREVIEW_SIZE.1 as f64 / height as f64)
        .min(1.0);
    let even = |size: f64| ((size / 2.0).round() as u32).max(1) * 2;
    (even(width as f64 * scale), even(height as f64 * scale))
}
