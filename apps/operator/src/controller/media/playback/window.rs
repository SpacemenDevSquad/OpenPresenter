//! Opening and closing the Playback window.

use crate::controller::Controller;
use crate::controller::media::playback::controls::{PREVIEW_SIZE, preview_size, volume_factor};
use crate::controller::media::playback::session::PlaybackSession;
use crate::controller::media::playback::trimming::MIN_LENGTH_MS;
use crate::ui::PlaybackWindow;
use media::{PreviewEvent, PreviewFrame, VideoPreview};
use model::Element;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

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
                crate::controller::window::show_error(
                    "Couldn't open the Playback window",
                    &error.to_string(),
                );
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
                crate::controller::window::show_error(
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
}

/// Connects the window's buttons, timebar and fields. The controller may be
/// busy when the window reports (for example while it hides the window), so
/// reports then are dropped.
pub(crate) fn connect(window: &PlaybackWindow) {
    use crate::controller::try_with_controller as with;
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
        crate::controller::with_controller(|c| c.playback_close(apply));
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
                    crate::controller::try_with_controller(|c| c.playback_frame(serial, frame));
                }
            });
        }
        PreviewEvent::Ended => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::controller::with_controller(|c| c.playback_stopped(serial, None));
            });
        }
        PreviewEvent::Failed(reason) => {
            let _ = slint::invoke_from_event_loop(move || {
                crate::controller::with_controller(|c| c.playback_stopped(serial, Some(reason)));
            });
        }
    }
}
