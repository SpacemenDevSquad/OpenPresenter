//! Draws slides on a background thread, ahead of time.
//!
//! Laying out and drawing text takes milliseconds. Doing it on the window
//! thread would stall transitions, so a single worker thread owns a
//! [`SlideRenderer`] and sends finished images back through the event loop.

pub(crate) mod stored_media;

use crate::slides::prerender::stored_media::{
    FoundPiece, database_image_info, database_images, database_media,
};
use model::{Slide, SlideSize};
use slide_render::{MovingLayers, RenderedSlide, SlideRenderer};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

/// A request to draw one slide at one size.
#[derive(Debug, Clone)]
pub struct Request {
    /// The presentation's slides, shared (cheap to clone).
    pub slides: Arc<[Slide]>,
    /// The size the slides are designed at (ADR-0005).
    pub slide_size: SlideSize,
    /// Changes whenever a new presentation is loaded, so images of an old
    /// presentation can be recognized and thrown away.
    pub presentation_version: u64,
    /// Which slide.
    pub slide_index: usize,
    /// What a Song info text box shows while it is live (ADR-0010).
    pub song_info: String,
    /// The screen of the displays it is for (ADR-0010): what they show is
    /// built from the slide with [`model::Design::screen_view`]. `None`
    /// for the default look.
    pub screen: Option<Arc<model::Screen>>,
    /// Which of the output's screens that is (part of the image's key).
    pub look: Option<usize>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Changes whenever the output size changes, so results drawn for an
    /// old size can be recognized and thrown away.
    pub generation: u64,
    /// A prop to lay over the outputs (ADR-0014): its id. The slide
    /// (`slides[slide_index]`) is then the prop's, drawn on a see-through
    /// background, and `presentation_version` is the prop's version.
    pub prop: Option<i64>,
}

/// A finished drawing, or why it failed.
#[derive(Debug)]
pub struct Finished {
    /// The request this answers.
    pub request: Request,
    /// The image, or the error message.
    pub result: Result<Drawn, slide_render::RenderError>,
    /// How long drawing took (for logging).
    pub elapsed: Duration,
    /// The slide's sounds (ADR-0012), which play while it is live.
    pub sounds: Vec<FoundSound>,
    /// The slide's live sound inputs (ADR-0013), which play while it is
    /// live.
    pub live_sounds: Vec<FoundLiveSound>,
}

/// A live sound input on a slide (ADR-0013).
#[derive(Debug, Clone, PartialEq)]
pub struct FoundLiveSound {
    /// The sound input's id.
    pub device: String,
    /// How much its sound is multiplied by.
    pub volume: f64,
}

/// A sound on a slide, and its file.
#[derive(Debug, Clone)]
pub struct FoundSound {
    /// Which sound.
    pub media: model::MediaId,
    /// Its file, `None` if missing.
    pub file: Option<PathBuf>,
    /// How it plays (trim, skips, Loop, volume).
    pub audio: model::AudioBox,
}

/// What a slide was drawn as.
#[derive(Debug)]
pub enum Drawn {
    /// One image.
    Plain(RenderedSlide),
    /// A slide with moving elements (ADR-0011): still images and
    /// the moving elements between them, with what the database says about
    /// each video, in the order of [`MovingLayers::moving`] (a message
    /// shows instead of a video that is missing or can't play, ADR-0011).
    Moving {
        /// What to draw, bottom to top.
        layers: Box<MovingLayers>,
        /// What plays for each moving element.
        pieces: Vec<FoundPiece>,
    },
}

/// Handle to the drawing thread. Dropping it stops the thread once it has
/// finished its current slide.
pub struct Prerenderer {
    requests: mpsc::Sender<Request>,
    /// The newest generation. Queued requests from older generations are
    /// skipped instead of drawn (window resizes come in bursts, e.g. while
    /// macOS animates into fullscreen).
    current_generation: Arc<AtomicU64>,
}

impl Prerenderer {
    /// Starts the drawing thread. `deliver` is called on that thread with
    /// each finished slide; it should hand the result to the window thread.
    pub fn start(deliver: impl Fn(Finished) + Send + 'static) -> std::io::Result<Self> {
        let (requests, receiver) = mpsc::channel::<Request>();
        let current_generation = Arc::new(AtomicU64::new(0));
        let thread_generation = current_generation.clone();
        thread::Builder::new()
            .name("slide-render".into())
            .spawn(move || {
                let mut renderer = SlideRenderer::new();
                renderer.set_image_source(database_images());
                let video_file = database_media();
                let image_info = database_image_info();
                // Videos move, and so do animated GIFs (ADR-0009): GIFs
                // are only kept as GIFs when they have several frames.
                let gif_size = |element: &model::Element| match element {
                    model::Element::Image(image) => image_info(&image.image)
                        .filter(|(kind, _, _)| *kind == model::ImageKind::Gif)
                        .map(|(_, width, height)| (width, height)),
                    _ => None,
                };
                for request in receiver {
                    if request.generation < thread_generation.load(Ordering::Relaxed) {
                        continue;
                    }
                    let Some(slide) = request.slides.get(request.slide_index) else {
                        continue;
                    };
                    let started = Instant::now();
                    // A prop (ADR-0014): drawn alone, see-through, to lay
                    // over the outputs; it has no moving parts or sounds.
                    if request.prop.is_some() {
                        let result = renderer
                            .render_overlay(
                                slide,
                                request.slide_size,
                                request.width,
                                request.height,
                            )
                            .map(Drawn::Plain);
                        deliver(Finished {
                            request,
                            result,
                            elapsed: started.elapsed(),
                            sounds: Vec::new(),
                            live_sounds: Vec::new(),
                        });
                        continue;
                    }
                    // With a screen, or with its own boxes showing a
                    // slide's words (ADR-0010).
                    let view = match &request.screen {
                        Some(screen) => Some(screen.screen_view(
                            &request.slides,
                            request.slide_index,
                            request.slide_size,
                            &request.song_info,
                        )),
                        None => slide.with_text_sources(
                            &request.slides,
                            request.slide_index,
                            &request.song_info,
                        ),
                    };
                    let shown = view.as_ref().unwrap_or(slide);
                    let (size, width, height) = (request.slide_size, request.width, request.height);
                    // A slide with videos is always drawn as layers, so
                    // each video (or its message, if it can't play) goes
                    // between them (ADR-0011).
                    let result = renderer
                        .render_moving(shown, size, width, height, |element| {
                            match element {
                                model::Element::Video(_) => true,
                                // A camera or display (ADR-0013); a sound
                                // input has no picture.
                                model::Element::LiveInput(live) => live.is_picture(),
                                _ => gif_size(element).is_some(),
                            }
                        })
                        .and_then(|layers| match layers {
                            Some(layers) => {
                                let pieces = layers
                                    .moving()
                                    .map(|(element, _)| match element {
                                        model::Element::Video(video) => {
                                            FoundPiece::Video(video_file(&video.media))
                                        }
                                        model::Element::LiveInput(_) => FoundPiece::Live,
                                        model::Element::Image(image) => FoundPiece::Gif {
                                            image: image.image.clone(),
                                            size: gif_size(element).unwrap_or((1, 1)),
                                        },
                                        _ => FoundPiece::Video(None),
                                    })
                                    .collect();
                                Ok(Drawn::Moving {
                                    layers: Box::new(layers),
                                    pieces,
                                })
                            }
                            None => renderer
                                .render(shown, size, width, height)
                                .map(Drawn::Plain),
                        });
                    // The slide's own sounds, whatever look it is shown in;
                    // hidden ones (ADR-0005) don't play.
                    let sounds = slide
                        .elements
                        .iter()
                        .filter_map(|element| match element {
                            model::Element::Audio(audio) if !audio.hidden => Some(FoundSound {
                                media: audio.media.clone(),
                                file: video_file(&audio.media).and_then(|found| found.file),
                                audio: audio.clone(),
                            }),
                            _ => None,
                        })
                        .collect();
                    let live_sounds = slide
                        .elements
                        .iter()
                        .filter_map(|element| match element {
                            model::Element::LiveInput(live)
                                if !live.hidden && live.kind == model::LiveKind::Audio =>
                            {
                                Some(FoundLiveSound {
                                    device: live.source.as_ref()?.id.clone(),
                                    volume: live.volume_factor(),
                                })
                            }
                            _ => None,
                        })
                        .collect();
                    deliver(Finished {
                        request,
                        result,
                        elapsed: started.elapsed(),
                        sounds,
                        live_sounds,
                    });
                }
            })?;
        Ok(Self {
            requests,
            current_generation,
        })
    }

    /// Queues a slide to be drawn. Requests are handled in order, except
    /// that requests older than the newest generation seen are skipped.
    pub fn request(&self, request: Request) {
        self.current_generation
            .fetch_max(request.generation, Ordering::Relaxed);
        // Sending only fails if the thread has stopped, which only happens
        // when it panicked. There is nothing useful to do then but log it.
        if self.requests.send(request).is_err() {
            tracing::error!("slide drawing thread has stopped");
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/slides/prerender.rs"]
mod tests;
