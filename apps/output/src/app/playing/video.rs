//! Playing the videos and GIFs on the live slide.

use crate::app::UserEvent;
use crate::app::content::image::{Content, PieceSource, SlideImage, made_size};
use crate::app::playing::live_input::LivePicture;
use crate::app::running::Running;

/// Tells players apart: the same video or GIF keeps playing when the next
/// slide has it too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PieceKey {
    Video(model::MediaId),
    Gif(model::ImageId),
    /// A live picture: the same source keeps playing when the next slide
    /// shows it too.
    Live(Option<LivePicture>),
}

/// What to play for a video on a slide.
#[derive(Debug, Clone)]
pub(crate) struct VideoPiece {
    /// Which video.
    pub(crate) media: model::MediaId,
    /// `None` if the file is missing.
    pub(crate) file: Option<std::path::PathBuf>,
    /// Its size in pixels, as recorded.
    pub(crate) size: (u32, u32),
    pub(crate) looping: bool,
    /// The parts that play (ADR-0011).
    pub(crate) trim: crate::video::player::trim::Trim,
    pub(crate) state: model::MediaState,
    /// How much its colors are multiplied by (ADR-0011).
    pub(crate) brightness: f32,
    /// How much its sound is multiplied by (ADR-0011).
    pub(crate) volume: f64,
}

/// A video or GIF being played (ADR-0011, ADR-0009): one decoder for every
/// output, its pictures in one texture.
pub(crate) struct Playing {
    /// Tells its reports (it failed) from other players'.
    pub(crate) id: u64,
    /// Which video or GIF. While its slide stays live a video keeps playing
    /// the same file, even if it was converted meanwhile (ADR-0011).
    pub(crate) key: PieceKey,
    /// The GIF's player (then `player` is `None`).
    gif: Option<crate::video::gif::GifPlayer>,
    /// A live picture's source (then `player` is `None`): its pictures
    /// come from the kept-open player in `live_pool` (ADR-0013).
    pub(crate) live: Option<LivePicture>,
    /// How much its sound is multiplied by, before Audio Output's volume
    /// (ADR-0012).
    pub(crate) volume: f64,
    /// Its file, `None` if missing (to tell a missing file from one that
    /// can't play).
    pub(crate) file: Option<std::path::PathBuf>,
    /// `None` once it failed: its texture then shows a message.
    pub(crate) player: Option<crate::video::player::Player>,
    pub(crate) texture: crate::gpu::textures::VideoTexture,
    /// Converted yet, or kept as it was: what the message says.
    pub(crate) state: model::MediaState,
    /// Where its sound goes (ADR-0012).
    pub(crate) route: crate::audio::output::Route,
}

impl Running {
    /// Plays the videos of the slide that should be on screen, one player
    /// per moving piece, and stops any others (ADR-0011). A video
    /// that was playing already carries on (motion backgrounds across
    /// slides), even from its old copy if it was converted meanwhile:
    /// never a switch on screen (ADR-0011). Only its Loop, Trim and Volume
    /// settings follow the slide (Trim from its next loop).
    pub(crate) fn play_target_video(&mut self, target: Content) {
        // Show's play button and bar follow the new slide at once.
        self.next_playback_report = std::time::Instant::now();
        // A slide's volume set by a macro lasts only while it is live
        // (ADR-0014).
        if self.slide_level_for.is_some_and(|slide| slide != target) {
            self.slide_level = 1.0;
            self.slide_level_for = None;
        }
        self.play_target_sounds(target);
        // No window yet (or none any more): nothing to play into. The
        // first window to open starts the videos (see `update`).
        if self.outputs.is_empty() {
            self.playing_for = None;
            if !self.playing.is_empty() {
                self.playing.clear();
                self.piece_players.clear();
                self.playing_serial += 1;
            }
            self.note_playing();
            return;
        }
        self.playing_for = Some(target);
        // The pieces, and the size each is shown at: the largest of the
        // outputs showing it.
        let mut wanted: Option<Vec<(PieceSource, (u32, u32))>> = None;
        for output in &self.outputs {
            let Some(SlideImage::Moving { pieces, .. }) = self
                .key_of(target, output)
                .and_then(|key| self.textures.get(&key))
            else {
                continue;
            };
            let wanted = wanted.get_or_insert_with(|| {
                pieces
                    .iter()
                    .map(|piece| (piece.source.clone(), (0, 0)))
                    .collect()
            });
            for ((_, shown), piece) in wanted.iter_mut().zip(pieces) {
                // Cropped (ADR-0006), only part of its picture shows: the
                // whole is made larger, so that part stays sharp.
                let [left, top, right, bottom] = piece.crop;
                let width = piece.rect[2] / (1.0 - left - right).max(0.01);
                let height = piece.rect[3] / (1.0 - top - bottom).max(0.01);
                shown.0 = shown.0.max(width.round() as u32);
                shown.1 = shown.1.max(height.round() as u32);
            }
        }
        let Some(wanted) = wanted else {
            if !self.playing.is_empty() {
                tracing::info!("videos stopped");
                self.playing.clear();
                self.piece_players.clear();
                self.playing_serial += 1;
                for output in &mut self.outputs {
                    output.composer = None;
                }
            }
            self.note_playing();
            return;
        };
        let Some(gpu) = &self.gpu else {
            return;
        };
        let mut old = std::mem::take(&mut self.playing);
        let mut playing: Vec<Playing> = Vec::with_capacity(wanted.len());
        let mut piece_players = Vec::with_capacity(wanted.len());
        let mut failed = Vec::new();
        for (source, shown) in wanted {
            let key = source.key();
            // Another copy of this GIF or live picture on the slide: the
            // same player.
            if matches!(key, PieceKey::Gif(_) | PieceKey::Live(_))
                && let Some(index) = playing.iter().position(|playing| playing.key == key)
            {
                piece_players.push(index);
                continue;
            }
            piece_players.push(playing.len());
            if let Some(index) = old.iter().position(|playing| playing.key == key) {
                let mut kept = old.remove(index);
                if let (Some(player), PieceSource::Video(video)) = (&kept.player, &source) {
                    player.set_looping(video.looping);
                    player.set_trim(video.trim.clone());
                    player.set_volume(video.volume * self.level());
                }
                if let PieceSource::Video(video) = &source {
                    kept.volume = video.volume;
                }
                playing.push(kept);
                continue;
            }
            let id = self.next_player;
            self.next_player += 1;
            let video = match source {
                PieceSource::Video(video) => video,
                PieceSource::Gif { image, size } => {
                    // At its own size: GIFs are small, and the GPU
                    // stretches it to its box.
                    playing.push(Playing {
                        id,
                        key,
                        gif: self.start_gif(image),
                        live: None,
                        file: None,
                        player: None,
                        texture: gpu.video_texture(size.0, size.1),
                        state: model::MediaState::Converted,
                        route: self.audio.route(),
                        volume: 1.0,
                    });
                    continue;
                }
                PieceSource::Live(live) => {
                    // From the kept-open player (ADR-0013), at its size: the
                    // GPU stretches it to its box.
                    let size = live
                        .picture
                        .as_ref()
                        .and_then(|picture| self.live_pool.get(picture))
                        .map_or((2, 2), |warm| warm.size);
                    playing.push(Playing {
                        id,
                        key,
                        gif: None,
                        live: live.picture,
                        file: None,
                        player: None,
                        texture: gpu.video_texture(size.0, size.1),
                        state: model::MediaState::Converted,
                        route: self.audio.route(),
                        volume: 1.0,
                    });
                    continue;
                }
            };
            let size = made_size(video.size, shown);
            let route = self.audio.route();
            let player = video.file.as_deref().and_then(|path| {
                self.start_player(
                    id,
                    path,
                    crate::video::player::PlaySettings {
                        looping: video.looping,
                        trim: video.trim.clone(),
                        volume: video.volume * self.level(),
                        from_ms: None,
                        audio_sink: self.audio.sink(),
                        size: Some(size),
                        sound_only: false,
                    },
                )
            });
            if player.is_none() {
                failed.push(id);
            }
            playing.push(Playing {
                id,
                key,
                gif: None,
                live: None,
                file: video.file,
                player,
                texture: gpu.video_texture(size.0, size.1),
                state: video.state,
                route,
                volume: video.volume,
            });
        }
        // Videos no longer wanted stop here (their sound too); live
        // pictures off screen stay open but drop their pictures.
        drop(old);
        for (picture, warm) in &self.live_pool {
            warm.player.set_showing(
                playing
                    .iter()
                    .any(|playing| playing.live.as_ref() == Some(picture)),
            );
        }
        tracing::info!(videos = playing.len(), "playing the slide's videos");
        self.playing = playing;
        self.piece_players = piece_players;
        self.playing_serial += 1;
        for output in &mut self.outputs {
            output.composer = None;
        }
        self.note_playing();
        for id in failed {
            self.show_video_message(id);
        }
    }

    /// Tells the sound device watcher whether anything plays (ADR-0012).
    pub(crate) fn note_playing(&self) {
        self.audio.set_playing(
            self.playing.iter().any(|playing| playing.player.is_some())
                || self.sounds.iter().any(|sound| sound.player.is_some())
                || self.live_sounds.iter().any(|sound| sound.player.is_some()),
        );
    }

    /// Starts playing the animated GIF `image` (ADR-0009). Its bytes are
    /// read from the database on its own thread, never the window's. Its
    /// new frames wake the window thread like videos' (`frames_pending`).
    fn start_gif(&self, image: model::ImageId) -> Option<crate::video::gif::GifPlayer> {
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        let load = move || {
            database::library_path()
                .and_then(|path| database::Database::open(&path))
                .ok()?
                .image(&image)
                .ok()
                .flatten()
                .map(|stored| stored.bytes)
        };
        crate::video::gif::GifPlayer::start(load, move || {
            if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                let _ = frames.send_event(UserEvent::VideoFrame);
            }
        })
        .map_err(|error| tracing::warn!(%error, "couldn't play an animated GIF"))
        .ok()
    }

    /// Starts player `id` for the file at `path`, or `None` (logged) if it
    /// can't start. Its new pictures wake the window thread through
    /// `frames_pending`, once for all players.
    pub(crate) fn start_player(
        &self,
        id: u64,
        path: &std::path::Path,
        settings: crate::video::player::PlaySettings,
    ) -> Option<crate::video::player::Player> {
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        let failures = self.proxy.clone();
        let lost = self.proxy.clone();
        let looping = settings.looping;
        match crate::video::player::Player::start(
            path,
            settings,
            move || {
                if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    let _ = frames.send_event(UserEvent::VideoFrame);
                }
            },
            move || {
                let _ = failures.send_event(UserEvent::VideoFailed(id));
            },
            move || {
                let _ = lost.send_event(UserEvent::AudioLost);
            },
        ) {
            Ok(player) => {
                tracing::info!(file = %path.display(), looping, "video playing");
                Some(player)
            }
            Err(error) => {
                tracing::error!(%error, file = %path.display(), "couldn't play the video");
                None
            }
        }
    }

    /// Playing videos have new pictures: copies each to the GPU once, then
    /// draws every output showing them once (however many videos moved),
    /// and asks those windows to redraw (ADR-0011).
    pub(crate) fn video_frame(&mut self) {
        self.frames_pending
            .store(false, std::sync::atomic::Ordering::Release);
        let Some(gpu) = &self.gpu else {
            return;
        };
        let mut moved = false;
        for playing in &self.playing {
            if let Some(frame) = playing
                .gif
                .as_ref()
                .and_then(crate::video::gif::GifPlayer::take_frame)
            {
                gpu.write_video_frame(
                    &playing.texture,
                    frame.width,
                    frame.height,
                    frame.width * 4,
                    &frame.rgba,
                );
                moved = true;
                continue;
            }
            let Some(frame) = playing
                .player
                .as_ref()
                .and_then(crate::video::player::Player::take_frame)
                .or_else(|| {
                    playing
                        .live
                        .as_ref()
                        .and_then(|picture| self.live_pool.get(picture))
                        .and_then(|warm| warm.player.take_frame())
                })
            else {
                continue;
            };
            frame.with_pixels(|width, height, pixels| match pixels {
                crate::video::player::Pixels::Rgba { stride, rgba } => {
                    gpu.write_video_frame(&playing.texture, width, height, stride, rgba);
                }
                crate::video::player::Pixels::Yuv(frame) => {
                    gpu.write_yuv_frame(&playing.texture, &frame);
                }
            });
            moved = true;
        }
        if !moved {
            return;
        }
        for output in &self.outputs {
            if let Some((_, _, composer)) = &output.composer {
                composer.compose(gpu);
                output.window().request_redraw();
            }
        }
    }
}
