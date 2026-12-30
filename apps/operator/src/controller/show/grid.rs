//! The slides on the Show tab.

use crate::controller::{Controller, editor};
use crate::previews::{self, Drawn, Purpose};
use crate::ui;
use crate::ui::{ItemData, SlideData};
use model::SlideSize;
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, VecModel};
use std::rc::Rc;

/// Size of the grid images (16:9).
pub(crate) const THUMBNAIL_SIZE: (u32, u32) = (320, 180);

impl Controller {
    /// A preview image was drawn.
    pub fn drawn(&mut self, drawn: Drawn) {
        if let Purpose::Editor { serial } = drawn.purpose {
            self.editor_drawn(serial, drawn);
            return;
        }
        if let Purpose::Sprite { drag, index } = drawn.purpose {
            self.sprite_drawn(drag, index, &drawn.image);
            return;
        }
        if let Purpose::CropWhole { serial } = drawn.purpose {
            self.crop_whole_drawn(serial, &drawn.image);
            return;
        }
        if let Purpose::ImportPreview { serial } = drawn.purpose {
            self.theme_preview_drawn(serial, &drawn.image);
            return;
        }
        if let Purpose::Prop { version, index } = drawn.purpose {
            self.prop_drawn(version, index, &drawn.image);
            return;
        }
        if let Purpose::StoredPicture { version, index } = drawn.purpose {
            self.stored_picture_drawn(version, index, &drawn.image);
            return;
        }
        if let Purpose::Design { version, index } = drawn.purpose {
            self.design_thumbnail_drawn(version, index, &drawn.image);
            return;
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let image = to_slint_image(&drawn.image);
        match drawn.purpose {
            Purpose::Thumbnail { version, index } => {
                if version != self.version {
                    return;
                }
                let Some((model, row)) = self.locate(index) else {
                    return;
                };
                if let Some(mut data) = model.row_data(row) {
                    data.thumbnail = image;
                    data.has_thumbnail = true;
                    model.set_row_data(row, data);
                }
            }
            Purpose::OutputPreview { serial } => {
                if serial == self.preview_serial {
                    let output_preview = ui.global::<ui::OutputPreview>();
                    output_preview.set_image(image);
                    output_preview.set_has_image(true);
                }
            }
            Purpose::Editor { .. }
            | Purpose::Sprite { .. }
            | Purpose::CropWhole { .. }
            | Purpose::Design { .. }
            | Purpose::Prop { .. }
            | Purpose::StoredPicture { .. }
            | Purpose::ImportPreview { .. } => {}
        }
    }

    /// Fills the slide grid with the presentation, or with the opened
    /// library deck, and asks for thumbnails.
    pub(crate) fn show_grid(&mut self) {
        self.version += 1;
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.shown_items = match &self.viewing {
            Some((_, deck)) => vec![deck.to_item()],
            None => self.presentation.items.clone(),
        };
        let show = ui.global::<ui::Show>();
        show.set_viewing_deck(
            self.viewing
                .as_ref()
                .map(|(_, deck)| deck.title.clone())
                .unwrap_or_default()
                .into(),
        );
        self.slide_models.clear();
        let mut items = Vec::new();
        let mut index = 0;
        for item in &self.shown_items {
            let slide_size = item.slide_size;
            // Only a section's first slide shows its label (ADR-0005).
            let starts = model::section_starts(&item.slides);
            let slides: Vec<SlideData> = item
                .slides
                .iter()
                .zip(starts)
                .enumerate()
                .map(|(place, (slide, starts_section))| {
                    let label = slide.label.as_ref();
                    let data = SlideData {
                        index: index as i32,
                        number: place as i32 + 1,
                        text: slide.text().into(),
                        thumbnail: slint::Image::default(),
                        has_thumbnail: false,
                        selected: false,
                        has_label: label.is_some(),
                        label_color: label
                            .map(|label| editor::colors::to_slint_color(label.color))
                            .unwrap_or_default(),
                        label: label
                            .filter(|_| starts_section)
                            .map(|label| label.name.clone())
                            .unwrap_or_default()
                            .into(),
                        disabled: slide.disabled,
                        has_actions: !slide.actions.is_empty(),
                        editing: false,
                        editing_color: slint::Color::default(),
                        faces: ModelRc::default(),
                    };
                    let mut data = data;
                    if self.viewing.is_none() && self.mirroring_active() {
                        let (faces, color) = self.slide_presence(slide.tag.raw());
                        crate::controller::mirroring::presence::set_presence(
                            &mut data, faces, color,
                        );
                    }
                    self.previews.request(previews::Job {
                        purpose: Purpose::Thumbnail {
                            version: self.version,
                            index,
                        },
                        slide: slide.clone(),
                        slide_size,
                        caret_box: None,
                        width: THUMBNAIL_SIZE.0,
                        height: THUMBNAIL_SIZE.1,
                    });
                    index += 1;
                    data
                })
                .collect();
            let model = Rc::new(VecModel::from(slides));
            self.slide_models.push(model.clone());
            let (divider, color) = match item.kind {
                model::ItemKind::Divider { color } => (true, editor::colors::to_slint_color(color)),
                model::ItemKind::Deck => (false, slint::Color::default()),
            };
            items.push(ItemData {
                title: item.title.clone().into(),
                slides: ModelRc::from(model),
                divider,
                color,
            });
        }
        show.set_items(ModelRc::new(VecModel::from(items)));
        let source = self.viewing.as_ref().map(|(id, _)| *id);
        if source != self.selection_source {
            self.selection_source = source;
            self.slide_selection.clear();
            self.selection_anchor = None;
        }
        self.show_slide_selection();
        self.editor_refresh();
        // The Reflow tab lists the same slides (ADR-0006).
        self.show_reflow();
    }

    /// The slide size of slide `index` of what the grid shows: its deck's
    /// (ADR-0005). The default size if there is no such slide.
    pub(crate) fn slide_size_at(&self, index: usize) -> SlideSize {
        match &self.viewing {
            Some((_, deck)) => deck.slide_size,
            None => self
                .presentation
                .slides_with_decks()
                .nth(index)
                .map(|(_, deck)| deck.slide_size)
                .unwrap_or_default(),
        }
    }
}

pub(crate) fn to_slint_image(image: &slide_render::RenderedSlide) -> slint::Image {
    let buffer = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &image.rgba,
        image.width,
        image.height,
    );
    slint::Image::from_rgba8_premultiplied(buffer)
}
