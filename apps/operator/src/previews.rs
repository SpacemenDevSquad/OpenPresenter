//! Draws slide previews on a background thread.
//!
//! The operator shows a small image of every slide and, in the sidebar, an
//! image of what one display is showing. They're drawn with the same
//! `slide-render` code as the projector, so they look exactly like it, and
//! each is drawn once (ADR-0005). Drawing never happens on the UI thread.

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
                let mut thumbnails: VecDeque<Job> = VecDeque::new();
                let mut preview: Option<Job> = None;
                loop {
                    // Wait for work only when there's none queued.
                    if thumbnails.is_empty() && preview.is_none() {
                        match incoming.recv() {
                            Ok(job) => queue(job, &mut thumbnails, &mut preview),
                            Err(_) => return,
                        }
                    }
                    while let Ok(job) = incoming.try_recv() {
                        queue(job, &mut thumbnails, &mut preview);
                    }
                    // The output preview goes first: it shows what's live.
                    let job = match preview.take() {
                        Some(job) => job,
                        None => match thumbnails.pop_front() {
                            Some(job) => job,
                            None => continue,
                        },
                    };
                    if let Purpose::Thumbnail { version, .. } = job.purpose
                        && version < thread_version.load(Ordering::Relaxed)
                    {
                        continue;
                    }
                    match renderer.render(&job.slide, job.slide_size, job.width, job.height) {
                        Ok(image) => deliver(Drawn {
                            purpose: job.purpose,
                            image,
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

fn queue(job: Job, thumbnails: &mut VecDeque<Job>, preview: &mut Option<Job>) {
    match job.purpose {
        // A newer preview replaces an older one that wasn't drawn yet.
        Purpose::OutputPreview { .. } => *preview = Some(job),
        Purpose::Thumbnail { .. } => thumbnails.push_back(job),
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

    #[test]
    fn a_newer_preview_replaces_a_waiting_one() {
        let mut thumbnails = VecDeque::new();
        let mut preview = None;
        for serial in [1, 2] {
            queue(
                Job {
                    purpose: Purpose::OutputPreview { serial },
                    slide: Slide::from_text("x", SlideSize::default()),
                    slide_size: SlideSize::default(),
                    width: 1,
                    height: 1,
                },
                &mut thumbnails,
                &mut preview,
            );
        }
        assert_eq!(
            preview.map(|job| job.purpose),
            Some(Purpose::OutputPreview { serial: 2 })
        );
        assert!(thumbnails.is_empty());
    }
}
