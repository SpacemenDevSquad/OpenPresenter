//! Draws slides on a background thread, ahead of time.
//!
//! Laying out and drawing text takes milliseconds. Doing it on the window
//! thread would stall transitions, so a single worker thread owns a
//! [`SlideRenderer`] and sends finished images back through the event loop.

use model::{Slide, SlideSize};
use slide_render::{MovingLayers, RenderedSlide, SlideRenderer};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// A request to draw one slide at one size.
#[derive(Debug, Clone)]
pub struct Request {
    /// The presentation's slides, shared (cheap to clone).
    pub slides: Arc<[Slide]>,
    /// The size the slides are designed at (ADR-0009).
    pub slide_size: SlideSize,
    /// Changes whenever a new presentation is loaded, so images of an old
    /// presentation can be recognized and thrown away.
    pub presentation_version: u64,
    /// Which slide.
    pub slide_index: usize,
    /// The screen of the displays it is for (ADR-0035): what they show is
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
    /// A prop to lay over the outputs (ADR-0069): its id. The slide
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
    /// The slide's sounds (ADR-0055), which play while it is live.
    pub sounds: Vec<FoundSound>,
    /// The slide's live sound inputs (ADR-0076), which play while it is
    /// live.
    pub live_sounds: Vec<FoundLiveSound>,
}

/// A live sound input on a slide (ADR-0076).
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
    /// A slide with moving elements (ADR-0037, ADR-0053): still images and
    /// the moving elements between them, with what the database says about
    /// each video, in the order of [`MovingLayers::moving`] (a message
    /// shows instead of a video that is missing or can't play, ADR-0041).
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
                // Videos move, and so do animated GIFs (ADR-0054): GIFs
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
                    // A prop (ADR-0069): drawn alone, see-through, to lay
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
                    let view = request.screen.as_ref().map(|screen| {
                        screen.screen_view(&request.slides, request.slide_index, request.slide_size)
                    });
                    let shown = view.as_ref().unwrap_or(slide);
                    let (size, width, height) = (request.slide_size, request.width, request.height);
                    // A slide with videos is always drawn as layers, so
                    // each video (or its message, if it can't play) goes
                    // between them (ADR-0041, ADR-0053).
                    let result = renderer
                        .render_moving(shown, size, width, height, |element| {
                            match element {
                                model::Element::Video(_) => true,
                                // A camera or display (ADR-0076); a sound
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
                    // hidden ones (ADR-0063) don't play.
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

/// Pictures for a renderer, read from the shared database (ADR-0023). The
/// thread opens its own connection; a picture that can't be read is left
/// off the slide (and logged by the renderer).
fn database_images() -> Box<dyn slide_render::ImageSource> {
    let database = database::default_path()
        .and_then(|path| database::Database::open(&path))
        .inspect(|database| {
            // The operator may be writing at that moment: wait a little.
            if let Err(error) = database.set_busy_timeout(std::time::Duration::from_secs(2)) {
                tracing::warn!(%error, "couldn't set the database's wait time");
            }
        })
        .map_err(|error| tracing::warn!(%error, "pictures can't be read from the database"))
        .ok();
    Box::new(move |id: &model::ImageId| database.as_ref()?.image(id).ok().flatten())
}

/// What plays for a moving element.
#[derive(Debug, Clone)]
pub enum FoundPiece {
    /// A video, with what the database says about it (`None` if it isn't
    /// recorded).
    Video(Option<FoundVideo>),
    /// A camera's live picture (ADR-0073): nothing to look up.
    Live,
    /// An animated GIF (ADR-0054): which picture, and its size.
    Gif {
        /// The picture.
        image: model::ImageId,
        /// Its size in pixels.
        size: (u32, u32),
    },
}

/// A picture's kind and size, read from the database (ADR-0054). The
/// thread opens its own connection.
fn database_image_info() -> impl Fn(&model::ImageId) -> Option<(model::ImageKind, u32, u32)> {
    let database = database::default_path()
        .and_then(|path| database::Database::open(&path))
        .ok();
    move |id: &model::ImageId| database.as_ref()?.image_info(id).ok().flatten()
}

/// What the database says about a video.
#[derive(Debug, Clone)]
pub struct FoundVideo {
    /// Its file, `None` if missing.
    pub file: Option<PathBuf>,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// Converted yet, or kept as it was (what to say if it can't play).
    pub state: model::MediaState,
}

/// Where a video's file is in the media folder (ADR-0037), if it is there,
/// with its size and state (ADR-0039), if it is recorded and the file is there. The thread opens its own
/// connection.
fn database_media() -> impl Fn(&model::MediaId) -> Option<FoundVideo> {
    let database = database::default_path()
        .and_then(|path| database::Database::open(&path))
        .map_err(|error| tracing::warn!(%error, "videos can't be found in the database"))
        .ok();
    let folder = database::media_folder().ok();
    move |id: &model::MediaId| {
        let media = database.as_ref()?.media(id).ok().flatten()?;
        let file = folder.as_ref()?.join(media.file);
        if !file.is_file() {
            tracing::warn!(video = id.as_str(), "a video's file is missing");
        }
        Some(FoundVideo {
            file: file.is_file().then_some(file),
            size: (media.width, media.height),
            state: media.state,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_requested_slides_in_order() {
        let slides: Arc<[Slide]> = vec![
            Slide::from_text("One", SlideSize::default()),
            Slide::from_text("Two", SlideSize::default()),
        ]
        .into();
        let (sender, receiver) = mpsc::channel();
        let prerenderer = Prerenderer::start(move |finished| {
            sender.send(finished).expect("test receiver alive");
        })
        .expect("thread starts");

        for slide_index in [1, 0] {
            prerenderer.request(Request {
                slides: slides.clone(),
                slide_size: SlideSize::default(),
                presentation_version: 0,
                slide_index,
                screen: None,
                look: None,
                width: 64,
                height: 36,
                generation: 7,
                prop: None,
            });
        }
        let first = receiver.recv().expect("first result");
        let second = receiver.recv().expect("second result");
        assert_eq!(first.request.slide_index, 1);
        assert_eq!(second.request.slide_index, 0);
        let Drawn::Plain(image) = first.result.expect("drawn") else {
            panic!("a slide without a video is one image");
        };
        assert_eq!((image.width, image.height), (64, 36));
        assert_eq!(first.request.generation, 7);
    }

    #[test]
    fn requests_from_older_generations_are_skipped() {
        let slides: Arc<[Slide]> = vec![
            Slide::from_text("A", SlideSize::default()),
            Slide::from_text("B", SlideSize::default()),
            Slide::from_text("C", SlideSize::default()),
        ]
        .into();
        let (sender, receiver) = mpsc::channel();
        let prerenderer = Prerenderer::start(move |finished| {
            sender.send(finished).expect("test receiver alive");
        })
        .expect("thread starts");

        for (slide_index, generation) in [(0, 1), (1, 0), (2, 1)] {
            prerenderer.request(Request {
                slides: slides.clone(),
                slide_size: SlideSize::default(),
                presentation_version: 0,
                slide_index,
                screen: None,
                look: None,
                width: 16,
                height: 16,
                generation,
                prop: None,
            });
        }
        let drawn: Vec<usize> = (0..2)
            .map(|_| receiver.recv().expect("result").request.slide_index)
            .collect();
        assert_eq!(drawn, [0, 2], "slide 1 was requested for an old size");
    }

    #[test]
    fn out_of_range_requests_are_skipped() {
        let slides: Arc<[Slide]> = vec![Slide::from_text("Only", SlideSize::default())].into();
        let (sender, receiver) = mpsc::channel();
        let prerenderer = Prerenderer::start(move |finished| {
            sender.send(finished).expect("test receiver alive");
        })
        .expect("thread starts");

        for slide_index in [5, 0] {
            prerenderer.request(Request {
                slides: slides.clone(),
                slide_size: SlideSize::default(),
                presentation_version: 0,
                slide_index,
                screen: None,
                look: None,
                width: 16,
                height: 16,
                generation: 0,
                prop: None,
            });
        }
        assert_eq!(
            receiver.recv().expect("result").request.slide_index,
            0,
            "the invalid request should produce nothing"
        );
    }
}
