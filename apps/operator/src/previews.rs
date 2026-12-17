//! Draws slide previews on a background thread.
//!
//! The operator shows a small image of every slide and, in the sidebar, an
//! image of what one display is showing. They're drawn with the same
//! `slide-render` code as the projector, so they look exactly like it, and
//! each is drawn once (ADR-0001). Drawing never happens on the UI thread.

use model::{Slide, SlideSize};
use slide_render::{RenderedSlide, SlideRenderer};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;

/// What an image is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The grid image of a slide, for one version of the presentation.
    Thumbnail {
        /// Presentation version (thumbnails of older versions are skipped).
        version: u64,
        /// Slide number across the presentation.
        index: usize,
    },
    /// The sidebar's output preview. Only the newest request matters.
    OutputPreview {
        /// Increases with every request.
        serial: u64,
    },
    /// The slide in the editor. Only the newest request matters.
    Editor {
        /// Increases with every request.
        serial: u64,
    },
    /// The theme dialog's preview of an import (ADR-0010). Only the
    /// newest request matters.
    ImportPreview {
        /// Increases with every request.
        serial: u64,
    },
    /// A prop's or theme's image in the Overlays tab's list.
    Design {
        /// The list's version (images of older lists are ignored).
        version: u64,
        /// The design's place in the list.
        index: usize,
    },
    /// A prop's picture in the quick menu on Show.
    Prop {
        /// The list's version (images of older lists are ignored).
        version: u64,
        /// The prop's place in the list.
        index: usize,
    },
    /// The editor's element in crop mode drawn whole (ADR-0006), its
    /// only element: shown faintly around the cropped one.
    CropWhole {
        /// The drawing's number (older ones are ignored).
        serial: u64,
    },
    /// One element of the editor's slide drawn alone (transparent around
    /// it), which the editor moves while the element is dragged.
    Sprite {
        /// The drag it is for.
        drag: u64,
        /// The element.
        index: usize,
    },
}

/// A drawing job.
#[derive(Debug, Clone)]
pub struct Job {
    /// What it's for.
    pub purpose: Purpose,
    /// The slide to draw.
    pub slide: Slide,
    /// The size the slide is designed at.
    pub slide_size: SlideSize,
    /// For the editor: the text box being typed into, whose caret
    /// positions are measured too (ADR-0006).
    pub caret_box: Option<usize>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

/// A finished image.
#[derive(Debug)]
pub struct Drawn {
    /// What it's for.
    pub purpose: Purpose,
    /// The image.
    pub image: RenderedSlide,
    /// For the editor: the size each text box is drawn at, in slide pixels
    /// (see [`SlideRenderer::fitted_font_sizes`]). Empty otherwise.
    pub fitted_sizes: Vec<u32>,
    /// For the editor: the box being typed into and where its caret can
    /// stand.
    pub geometry: Option<(usize, slide_render::TextGeometry)>,
}

/// Handle to the drawing thread.
pub struct Previews {
    jobs: mpsc::Sender<Job>,
    /// Newest presentation version; older thumbnail jobs are skipped.
    current_version: Arc<AtomicU64>,
}

impl Previews {
    /// Starts the drawing thread. `deliver` is called on it with each image.
    pub fn start(deliver: impl Fn(Drawn) + Send + 'static) -> std::io::Result<Self> {
        let (jobs, incoming) = mpsc::channel::<Job>();
        let current_version = Arc::new(AtomicU64::new(0));
        let thread_version = current_version.clone();
        thread::Builder::new()
            .name("previews".into())
            .spawn(move || {
                let mut renderer = SlideRenderer::new();
                renderer.set_image_source(database_images());
                let mut queues = Queues::default();
                loop {
                    // Wait for work only when there's none queued.
                    if queues.is_empty() {
                        match incoming.recv() {
                            Ok(job) => queues.add(job),
                            Err(_) => return,
                        }
                    }
                    while let Ok(job) = incoming.try_recv() {
                        queues.add(job);
                    }
                    let Some(job) = queues.next() else {
                        continue;
                    };
                    if let Purpose::Thumbnail { version, .. } = job.purpose
                        && version < thread_version.load(Ordering::Relaxed)
                    {
                        continue;
                    }
                    let drawn = match job.purpose {
                        Purpose::CropWhole { .. } => match job.slide.elements.first() {
                            Some(element) => {
                                renderer.set_show_audio(false);
                                renderer.render_element(element, job.width, job.height)
                            }
                            None => continue,
                        },
                        Purpose::Sprite { index, .. } => match job.slide.elements.get(index) {
                            Some(element) => {
                                // A dragged sound shows its icon (ADR-0012).
                                renderer.set_show_audio(true);
                                renderer.render_element(element, job.width, job.height)
                            }
                            None => continue,
                        },
                        // Empty parts stay see-through: the editor shows
                        // squares there.
                        Purpose::Editor { .. } => {
                            renderer.set_show_audio(true);
                            renderer.render_overlay(
                                &job.slide,
                                job.slide_size,
                                job.width,
                                job.height,
                            )
                        }
                        _ => {
                            // Sounds are icons for the operator, but not in
                            // the preview of what the audience sees
                            // (ADR-0012).
                            renderer.set_show_audio(!matches!(
                                job.purpose,
                                Purpose::OutputPreview { .. }
                            ));
                            renderer.render(&job.slide, job.slide_size, job.width, job.height)
                        }
                    };
                    let geometry =
                        job.caret_box
                            .and_then(|index| match job.slide.elements.get(index) {
                                Some(model::Element::Text(text_box)) => {
                                    Some((index, renderer.text_geometry(text_box)))
                                }
                                _ => None,
                            });
                    let fitted_sizes = match job.purpose {
                        Purpose::Editor { .. } => renderer.fitted_font_sizes(&job.slide),
                        _ => Vec::new(),
                    };
                    match drawn {
                        Ok(image) => deliver(Drawn {
                            purpose: job.purpose,
                            image,
                            fitted_sizes,
                            geometry,
                        }),
                        Err(error) => tracing::warn!(%error, "could not draw a preview"),
                    }
                }
            })?;
        Ok(Self {
            jobs,
            current_version,
        })
    }

    /// Queues a job.
    pub fn request(&self, job: Job) {
        if let Purpose::Thumbnail { version, .. } = job.purpose {
            self.current_version.fetch_max(version, Ordering::Relaxed);
        }
        if self.jobs.send(job).is_err() {
            tracing::error!("preview drawing thread has stopped");
        }
    }
}

/// Jobs waiting to be drawn.
#[derive(Default)]
struct Queues {
    thumbnails: VecDeque<Job>,
    preview: Option<Job>,
    editor: Option<Job>,
    sprites: VecDeque<Job>,
}

impl Queues {
    fn is_empty(&self) -> bool {
        self.thumbnails.is_empty()
            && self.preview.is_none()
            && self.editor.is_none()
            && self.sprites.is_empty()
    }

    fn add(&mut self, job: Job) {
        match job.purpose {
            // A newer image replaces an older one that wasn't drawn yet.
            Purpose::OutputPreview { .. } => self.preview = Some(job),
            Purpose::Editor { .. } => self.editor = Some(job),
            Purpose::Thumbnail { .. }
            | Purpose::Design { .. }
            | Purpose::Prop { .. }
            | Purpose::ImportPreview { .. } => self.thumbnails.push_back(job),
            Purpose::Sprite { .. } | Purpose::CropWhole { .. } => self.sprites.push_back(job),
        }
    }

    /// A dragged element's own image goes first (the mouse is moving it),
    /// then the editor (someone is typing or dragging), then the output
    /// preview (it shows what's live), then thumbnails.
    fn next(&mut self) -> Option<Job> {
        self.sprites
            .pop_front()
            .or_else(|| self.editor.take())
            .or_else(|| self.preview.take())
            .or_else(|| self.thumbnails.pop_front())
    }
}

/// Pictures for a renderer, and videos' posters, read from the shared
/// database (ADR-0009, ADR-0011). The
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
    Box::new(DatabaseImages(database))
}

/// Pictures and videos' posters (ADR-0011) from the database.
struct DatabaseImages(Option<database::Database>);

impl slide_render::ImageSource for DatabaseImages {
    fn load(&self, id: &model::ImageId) -> Option<model::StoredImage> {
        self.0.as_ref()?.image(id).ok().flatten()
    }

    fn poster(&self, media: &model::MediaId) -> Option<model::StoredImage> {
        self.0.as_ref()?.media_poster(media).ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thumbnail(version: u64, index: usize) -> Job {
        Job {
            purpose: Purpose::Thumbnail { version, index },
            slide: Slide::from_text("Hello", SlideSize::default()),
            slide_size: SlideSize::default(),
            caret_box: None,
            width: 32,
            height: 18,
        }
    }

    #[test]
    fn draws_thumbnails_and_skips_old_versions() {
        let (sender, receiver) = mpsc::channel();
        let previews = Previews::start(move |drawn| {
            sender.send(drawn).expect("test receiver alive");
        })
        .expect("thread starts");
        previews.request(thumbnail(2, 0));
        previews.request(thumbnail(1, 0));
        previews.request(thumbnail(2, 1));
        let first = receiver.recv().expect("drawn");
        let second = receiver.recv().expect("drawn");
        assert_eq!(
            first.purpose,
            Purpose::Thumbnail {
                version: 2,
                index: 0
            }
        );
        assert_eq!(
            second.purpose,
            Purpose::Thumbnail {
                version: 2,
                index: 1
            }
        );
        assert_eq!((first.image.width, first.image.height), (32, 18));
    }

    fn job(purpose: Purpose) -> Job {
        Job {
            purpose,
            slide: Slide::from_text("x", SlideSize::default()),
            slide_size: SlideSize::default(),
            caret_box: None,
            width: 1,
            height: 1,
        }
    }

    #[test]
    fn newer_previews_replace_waiting_ones_and_the_editor_goes_first() {
        let mut queues = Queues::default();
        queues.add(job(Purpose::Thumbnail {
            version: 1,
            index: 0,
        }));
        for serial in [1, 2] {
            queues.add(job(Purpose::OutputPreview { serial }));
            queues.add(job(Purpose::Editor { serial }));
        }
        let order: Vec<Purpose> = std::iter::from_fn(|| queues.next())
            .map(|job| job.purpose)
            .collect();
        assert_eq!(
            order,
            [
                Purpose::Editor { serial: 2 },
                Purpose::OutputPreview { serial: 2 },
                Purpose::Thumbnail {
                    version: 1,
                    index: 0
                },
            ]
        );
        assert!(queues.is_empty());
    }
}
