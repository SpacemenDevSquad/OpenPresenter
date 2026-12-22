//! Taking in the images that were drawn ahead.

use crate::app::content::image::{Content, GpuDraw, Piece, PieceSource, SlideImage};
use crate::app::playing::live_input::{LivePiece, live_picture};
use crate::app::playing::video::VideoPiece;
use crate::app::running::Running;
use crate::slides::prerender;
use std::time::Instant;

impl Running {
    pub(crate) fn slide_finished(&mut self, finished: prerender::Finished) {
        let request = finished.request;
        // A prop's image (ADR-0014).
        if let Some(prop) = request.prop {
            let size = (request.width, request.height);
            self.pending_props
                .remove(&(prop, request.presentation_version, size));
            match finished.result {
                Ok(prerender::Drawn::Plain(image)) => {
                    if let Some(gpu) = &self.gpu {
                        let view = gpu.upload(&image);
                        self.prop_images
                            .insert((prop, size), (request.presentation_version, view));
                    }
                }
                Ok(prerender::Drawn::Moving { .. }) => {}
                Err(error) => tracing::error!(prop, %error, "could not draw a prop"),
            }
            self.update(Instant::now());
            return;
        }
        let key = (
            request.presentation_version,
            request.slide_index,
            (request.width, request.height),
            request.look,
        );
        // Drawn with a screen that has changed since (a timer's next
        // second, ADR-0014): its newer drawing is on its way.
        if let Some(look) = request.look
            && self.looks.get(look).map(|screen| &**screen) != request.screen.as_deref()
        {
            return;
        }
        // Drawn before a macro changed a class on this slide (ADR-0014):
        // its newer drawing is on its way.
        if request.presentation_version == self.presentation_version
            && !std::sync::Arc::ptr_eq(&request.slides, &self.slides)
            && request.slides.get(request.slide_index) != self.slides.get(request.slide_index)
        {
            return;
        }
        if request.generation == self.generation {
            self.pending.remove(&key);
        }
        // Only the current presentation's sounds are worth keeping.
        let version = self.presentation_version;
        self.sounds_of
            .retain(|(presentation_version, _), _| *presentation_version == version);
        self.live_sounds_of
            .retain(|(presentation_version, _), _| *presentation_version == version);
        if request.presentation_version == version {
            self.sounds_of.insert(
                (request.presentation_version, request.slide_index),
                finished.sounds,
            );
            self.live_sounds_of.insert(
                (request.presentation_version, request.slide_index),
                finished.live_sounds,
            );
        }
        match finished.result {
            Ok(image) => {
                tracing::debug!(
                    slide = request.slide_index,
                    width = request.width,
                    height = request.height,
                    elapsed_ms = finished.elapsed.as_millis(),
                    "slide drawn"
                );
                if let Some(gpu) = &self.gpu
                    && self.wanted_images().contains(&key)
                    && !self.textures.contains_key(&key)
                {
                    let image = match image {
                        prerender::Drawn::Plain(image) => SlideImage::Plain(gpu.upload(&image)),
                        prerender::Drawn::Moving {
                            layers,
                            pieces: found,
                        } => {
                            let mut pieces = Vec::new();
                            let mut found = found.into_iter();
                            let draws = layers
                                .draws
                                .iter()
                                .filter_map(|draw| match draw {
                                    slide_render::LayerDraw::Still(image) => {
                                        Some(GpuDraw::Still(gpu.upload(image)))
                                    }
                                    slide_render::LayerDraw::Moving { element, rect } => {
                                        let source = match (element.as_ref(), found.next()?) {
                                            (
                                                model::Element::Video(video),
                                                prerender::stored_media::FoundPiece::Video(found),
                                            ) => PieceSource::Video(VideoPiece {
                                                media: video.media.clone(),
                                                file: found
                                                    .as_ref()
                                                    .and_then(|found| found.file.clone()),
                                                size: found.as_ref().map_or(
                                                    (video.frame.width, video.frame.height),
                                                    |found| found.size,
                                                ),
                                                looping: video.looping,
                                                trim: crate::video::player::trim::Trim {
                                                    parts: video.play_parts(),
                                                },
                                                state: found.map_or(
                                                    model::MediaState::Converted,
                                                    |found| found.state,
                                                ),
                                                brightness: video.brightness_factor(),
                                                volume: video.volume_factor(),
                                            }),
                                            (
                                                _,
                                                prerender::stored_media::FoundPiece::Gif {
                                                    image,
                                                    size,
                                                },
                                            ) => PieceSource::Gif { image, size },
                                            (
                                                model::Element::LiveInput(live),
                                                prerender::stored_media::FoundPiece::Live,
                                            ) => PieceSource::Live(LivePiece {
                                                picture: live_picture(live),
                                                brightness: live.brightness_factor(),
                                            }),
                                            _ => return None,
                                        };
                                        pieces.push(Piece {
                                            rect: *rect,
                                            rotation: element.frame().rotation as f32,
                                            crop: element
                                                .crop()
                                                .map_or([0.0; 4], |crop| crop.fractions()),
                                            source,
                                        });
                                        Some(GpuDraw::Piece(pieces.len() - 1))
                                    }
                                })
                                .collect();
                            SlideImage::Moving { draws, pieces }
                        }
                    };
                    self.textures.insert(key, image);
                }
            }
            Err(error) => {
                tracing::error!(slide = request.slide_index, %error, "could not draw slide")
            }
        }
        self.update(Instant::now());
    }

    /// The image of `content` for output `index`, if it's ready. For a slide
    /// with moving elements, the output's composer draws their current
    /// pictures into it (ADR-0011).
    pub(crate) fn output_image(
        &mut self,
        content: Content,
        index: usize,
    ) -> Option<wgpu::TextureView> {
        let gpu = self.gpu.as_ref()?;
        let Some(key) = self.key_of(content, &self.outputs[index]) else {
            return Some(gpu.black());
        };
        match self.textures.get(&key)? {
            SlideImage::Plain(view) => Some(view.clone()),
            SlideImage::Moving { draws, pieces } => {
                let serial = self.playing_serial;
                let output = &mut self.outputs[index];
                let current = output
                    .composer
                    .as_ref()
                    .is_some_and(|(shown, shown_serial, _)| {
                        *shown == key && *shown_serial == serial
                    });
                if !current {
                    // A piece whose video isn't playing (it couldn't start,
                    // logged) is left out: its background shows.
                    let layers: Vec<crate::gpu::composer::ComposerLayer<'_>> = draws
                        .iter()
                        .filter_map(|draw| match draw {
                            GpuDraw::Still(view) => Some((view, None, 1.0, 0.0, [0.0; 4])),
                            GpuDraw::Piece(index) => {
                                let piece = pieces.get(*index)?;
                                let playing = self
                                    .piece_players
                                    .get(*index)
                                    .and_then(|player| self.playing.get(*player))
                                    .filter(|playing| playing.key == piece.source.key())?;
                                Some((
                                    playing.texture.view(),
                                    Some(piece.rect),
                                    piece.source.brightness(),
                                    piece.rotation,
                                    piece.crop,
                                ))
                            }
                        })
                        .collect();
                    let composer = output.surface.composer(gpu, &layers);
                    output.composer = Some((key, serial, composer));
                }
                let (_, _, composer) = output.composer.as_ref()?;
                composer.compose(gpu);
                Some(composer.view())
            }
        }
    }
}
