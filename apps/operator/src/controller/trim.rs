//! The Trim window (ADR-0042): choosing where a video starts and stops.
//!
//! The editor's VIDEO section → Trim… opens a separate window that plays
//! the selected video (with its sound, through [`media::VideoPreview`]).
//! A timebar shows the whole video, with a bar at the start and the end:
//! drag them or type the times. Done saves them on the video element;
//! Cancel or closing the window throws them away.
//!
//! While the window is open, its video's waiting copy is kept even if the
//! video finishes converting meanwhile (it is the file being previewed);
//! it is deleted when the window closes, unless the video is live then.

use super::Controller;
use super::editor::EditorPlace;
use crate::ui::TrimWindow;
use media::{PreviewEvent, PreviewFrame, VideoPreview};
use model::Element;
use slint::{ComponentHandle, SharedPixelBuffer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The shortest part that can be chosen.
const MIN_LENGTH_MS: u64 = 100;

/// The largest the preview's pictures are; the window shows them scaled.
const PREVIEW_SIZE: (u32, u32) = (960, 540);

/// The open Trim window.
pub(super) struct TrimSession {
    window: TrimWindow,
    /// `None` if the video can't be played (its message is shown).
    preview: Option<VideoPreview>,
    /// Which video element it is for.
    place: EditorPlace,
    element: usize,
    media: model::MediaId,
    duration_ms: u64,
    start_ms: u64,
    end_ms: u64,
    playing: bool,
    muted: bool,
    /// Tells this window's preview reports from an earlier window's.
    serial: u64,
}

impl Controller {
    /// VIDEO → Trim…: opens the Trim window for the selected video (or
    /// brings it to the front if it is already open).
    pub fn trim_video(&mut self) {
        if let Some(session) = &self.trim {
            let _ = session.window.show();
            return;
        }
        let [element] = self.editor.selected[..] else {
            return;
        };
        let Some(Element::Video(video)) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(element))
        else {
            return;
        };
        let video = video.clone();
        let Some(place) = self.editor_place() else {
            return;
        };
        let stored = self
            .database()
            .and_then(|database| database.media(&video.media).ok().flatten());
        let window = match TrimWindow::new() {
            Ok(window) => window,
            Err(error) => {
                super::show_error("Couldn't open the Trim window", &error.to_string());
                return;
            }
        };
        self.trim_serial += 1;
        let serial = self.trim_serial;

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
            match VideoPreview::open(&file, width, height, reporter(serial)) {
                Ok(preview) => Some(preview),
                Err(error) => {
                    tracing::warn!(%error, file = %file.display(), "couldn't preview the video");
                    None
                }
            }
        });
        if preview.is_none() {
            window.set_message(
                if stored.is_some() {
                    "This video can't be played here."
                } else {
                    "Video File Missing\nPlease add video"
                }
                .into(),
            );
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
        if let Some(preview) = &preview {
            // Show where it starts.
            preview.seek(start_ms);
        }
        connect(&window);
        self.trim = Some(TrimSession {
            window,
            preview,
            place,
            element,
            media: video.media,
            duration_ms,
            start_ms,
            end_ms,
            playing: false,
            muted: false,
            serial,
        });
        self.show_trim(true);
        if let Some(session) = &self.trim
            && let Err(error) = session.window.show()
        {
            tracing::warn!(%error, "couldn't show the Trim window");
        }
    }

    /// The video whose waiting copy the Trim window is using, if open.
    pub(super) fn trim_held_video(&self) -> Option<&model::MediaId> {
        self.trim.as_ref().map(|session| &session.media)
    }

    /// Shows the times, the position and the buttons; with `texts`, also
    /// rewrites the time fields.
    fn show_trim(&self, texts: bool) {
        let Some(session) = &self.trim else {
            return;
        };
        let window = &session.window;
        let position = session
            .preview
            .as_ref()
            .and_then(VideoPreview::position_ms)
            .unwrap_or(session.start_ms)
            .min(session.duration_ms);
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
        window.set_muted(session.muted);
        if texts {
            window.set_start_text(format_time(session.start_ms).into());
            window.set_end_text(format_time(session.end_ms).into());
        }
    }

    /// A picture from the preview.
    fn trim_frame(&mut self, serial: u64, frame: PreviewFrame) {
        let Some(session) = self
            .trim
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

    /// The preview played to the end, or failed.
    fn trim_stopped(&mut self, serial: u64, failed: Option<String>) {
        let Some(session) = self
            .trim
            .as_mut()
            .filter(|session| session.serial == serial)
        else {
            return;
        };
        session.playing = false;
        if let Some(reason) = failed {
            tracing::warn!(reason, "the video preview failed");
            session.preview = None;
            session
                .window
                .set_message("This video can't be played here.".into());
        }
        self.show_trim(false);
    }

    /// Play or Pause. Playing again after the end starts at the start bar.
    pub fn trim_play_pause(&mut self) {
        let Some(session) = &mut self.trim else {
            return;
        };
        let Some(preview) = &session.preview else {
            return;
        };
        if session.playing {
            preview.pause();
        } else {
            let at_end = preview
                .position_ms()
                .is_none_or(|position| position + 50 >= session.duration_ms);
            if at_end {
                preview.seek(session.start_ms);
            }
            preview.play();
        }
        session.playing = !session.playing;
        self.show_trim(false);
    }

    /// Mute or Unmute.
    pub fn trim_toggle_mute(&mut self) {
        let Some(session) = &mut self.trim else {
            return;
        };
        session.muted = !session.muted;
        if let Some(preview) = &session.preview {
            preview.set_muted(session.muted);
        }
        self.show_trim(false);
    }

    /// While playing: moves the line on the timebar.
    pub fn trim_tick(&mut self) {
        self.show_trim(false);
    }

    /// A click or drag on the timebar: jumps there.
    pub fn trim_seek(&mut self, ms: f32) {
        if let Some(preview) = self
            .trim
            .as_ref()
            .and_then(|session| session.preview.as_ref())
        {
            preview.seek(ms.max(0.0) as u64);
        }
        self.show_trim(false);
    }

    /// The start bar was dragged (`ms`) or the Start field typed: moves the
    /// start, never past the end. The picture jumps there.
    pub fn trim_set_start(&mut self, ms: f32) {
        let Some(session) = &mut self.trim else {
            return;
        };
        session.start_ms = (ms.max(0.0) as u64).min(session.end_ms.saturating_sub(MIN_LENGTH_MS));
        if let Some(preview) = &session.preview {
            preview.seek(session.start_ms);
        }
        self.show_trim(true);
    }

    /// The end bar was dragged (`ms`) or the End field typed: moves the
    /// end, never before the start or past the video's end.
    pub fn trim_set_end(&mut self, ms: f32) {
        let Some(session) = &mut self.trim else {
            return;
        };
        session.end_ms = (ms.max(0.0) as u64).clamp(
            session.start_ms + MIN_LENGTH_MS,
            session.duration_ms.max(session.start_ms + MIN_LENGTH_MS),
        );
        if let Some(preview) = &session.preview {
            preview.seek(session.end_ms);
        }
        self.show_trim(true);
    }

    /// The Start field was typed in. Something that isn't a time puts the
    /// old one back.
    pub fn trim_set_start_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.trim_set_start(ms as f32),
            None => self.show_trim(true),
        }
    }

    /// The End field was typed in.
    pub fn trim_set_end_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.trim_set_end(ms as f32),
            None => self.show_trim(true),
        }
    }

    /// Done (`apply`), Cancel or the window's close button: closes the
    /// window, saving the times with Done. Its video's waiting copy is
    /// deleted now if it was converted meanwhile and isn't live.
    pub fn trim_close(&mut self, apply: bool) {
        if apply && let Some(session) = &self.trim {
            // A time typed but not yet entered counts too.
            let (start, end) = (
                session.window.get_start_text(),
                session.window.get_end_text(),
            );
            let (start_typed, end_typed) = (
                start != format_time(session.start_ms),
                end != format_time(session.end_ms),
            );
            if start_typed {
                self.trim_set_start_text(&start);
            }
            if end_typed {
                self.trim_set_end_text(&end);
            }
        }
        let Some(session) = self.trim.take() else {
            return;
        };
        let _ = session.window.hide();
        if apply {
            // The whole video: no end, so a longer converted file or a
            // rounding difference never cuts it short.
            let end_ms = (session.end_ms < session.duration_ms).then_some(session.end_ms);
            let found = self.editor_set_video_trim(
                &session.place,
                session.element,
                &session.media,
                session.start_ms,
                end_ms,
            );
            if !found {
                super::show_error(
                    "Couldn't trim the video",
                    "The video was removed or its slide isn't being edited anymore.",
                );
            }
        }
        // Dropped once this callback has returned: the window can't be
        // dropped from inside its own callback.
        slint::Timer::single_shot(std::time::Duration::ZERO, move || drop(session));
        self.delete_old_copies();
    }
}

/// Connects the window's buttons, timebar and fields. The controller may be
/// busy when the window reports (for example while it hides the window), so
/// reports then are dropped.
fn connect(window: &TrimWindow) {
    use crate::try_with_controller as with;
    window.on_play_pause(|| {
        with(|c| c.trim_play_pause());
    });
    window.on_toggle_mute(|| {
        with(|c| c.trim_toggle_mute());
    });
    window.on_tick(|| {
        with(|c| c.trim_tick());
    });
    window.on_seek(|ms| {
        with(|c| c.trim_seek(ms));
    });
    window.on_set_start(|ms| {
        with(|c| c.trim_set_start(ms));
    });
    window.on_set_end(|ms| {
        with(|c| c.trim_set_end(ms));
    });
    window.on_set_start_text(|text: slint::SharedString| {
        with(|c| c.trim_set_start_text(&text));
    });
    window.on_set_end_text(|text: slint::SharedString| {
        with(|c| c.trim_set_end_text(&text));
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
        crate::with_controller(|c| c.trim_close(apply));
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
                    crate::try_with_controller(|c| c.trim_frame(serial, frame));
                }
            });
        }
        PreviewEvent::Ended => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|c| c.trim_stopped(serial, None));
            });
        }
        PreviewEvent::Failed(reason) => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::with_controller(|c| c.trim_stopped(serial, Some(reason)));
            });
        }
    }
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
