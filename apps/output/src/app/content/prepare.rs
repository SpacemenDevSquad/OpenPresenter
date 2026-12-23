//! Drawing the slides that are likely to come next.

use crate::app::content::image::ImageKey;
use crate::app::running::Running;
use crate::slides::prerender;
use std::time::Instant;

impl Running {
    /// A video's file changed (it finished converting, ADR-0011): every
    /// image is drawn again, so slides showing it use the new file, and the
    /// video starts again from it.
    pub(crate) fn media_changed(&mut self, media: &model::MediaId) {
        tracing::info!(video = media.as_str(), "a video's file changed");
        self.textures.clear();
        self.pending.clear();
        self.generation += 1;
        for output in &mut self.outputs {
            output.showing = None;
            output.composer = None;
        }
        self.update(Instant::now());
    }

    /// Every slide image worth having right now: the live, next and previous
    /// slides at each output's size and look, most urgent first.
    pub(crate) fn wanted_images(&self) -> Vec<ImageKey> {
        let mut views: Vec<((u32, u32), Option<usize>)> = Vec::new();
        for output in &self.outputs {
            let view = self.view_of(output);
            if !views.contains(&view) {
                views.push(view);
            }
        }
        let mut wanted = Vec::new();
        for slide_index in self.show.slides_to_prepare() {
            for (size, look) in &views {
                wanted.push((self.presentation_version, slide_index, *size, *look));
            }
        }
        wanted
    }

    /// Keeps the wanted images drawn, and forgets the others.
    pub(crate) fn prepare_nearby_slides(&mut self) {
        let wanted = self.wanted_images();
        self.textures.retain(|key, _| wanted.contains(key));
        for key in wanted {
            if !self.textures.contains_key(&key) && self.pending.insert(key) {
                let (presentation_version, slide_index, (width, height), look) = key;
                self.prerenderer.request(prerender::Request {
                    slides: self.slides.clone(),
                    slide_size: self
                        .slide_sizes
                        .get(slide_index)
                        .copied()
                        .unwrap_or_default(),
                    presentation_version,
                    slide_index,
                    song_info: self.song_info_at(slide_index),
                    screen: look.and_then(|look| self.looks.get(look).cloned()),
                    look,
                    width,
                    height,
                    generation: self.generation,
                    prop: None,
                });
            }
        }
    }
}
