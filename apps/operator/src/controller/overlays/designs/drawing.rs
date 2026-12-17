//! The small pictures of designs.

use crate::controller::Controller;
use crate::controller::show::grid::{THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Purpose};
use model::Design;
use slide_render::RenderedSlide;
use slint::Model;

impl Controller {
    /// A design's thumbnail was drawn.
    pub(crate) fn design_thumbnail_drawn(
        &mut self,
        version: u64,
        index: usize,
        image: &RenderedSlide,
    ) {
        if version != self.designs.version {
            return;
        }
        if let Some(mut data) = self.designs.model.row_data(index) {
            data.thumbnail = to_slint_image(image);
            data.has_thumbnail = true;
            self.designs.model.set_row_data(index, data);
        }
    }

    pub(crate) fn request_design_thumbnail(&self, index: usize, design: &Design) {
        self.previews.request(previews::Job {
            purpose: Purpose::Design {
                version: self.designs.version,
                index,
            },
            slide: design.slide.clone(),
            slide_size: design.slide_size,
            caret_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
    }
}
