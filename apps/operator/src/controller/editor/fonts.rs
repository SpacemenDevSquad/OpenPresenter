//! Choosing a font and its weight.

use crate::controller::Controller;
use crate::ui::Editor;
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    pub(crate) fn fonts_listed(&mut self, families: Vec<slide_render::FontFamily>) {
        self.editor.font_families = Some(families);
        self.editor.loading_fonts = false;
        self.show_editor_elements();
        self.show_editor_toolbar();
    }

    /// Typing in the font search box.
    pub fn editor_search_fonts(&mut self, query: &str) {
        query.trim().clone_into(&mut self.editor.font_query);
        self.show_editor_fonts();
    }

    /// A font was chosen. A weight the new font doesn't have becomes the
    /// nearest one it does, so the text never falls back to another font.
    pub fn editor_set_font(&mut self, family: &str) {
        let weights = self.font_weights(family);
        let nearest = |weight: u16| {
            weights.as_ref().map_or(weight, |weights| {
                slide_render::nearest_weight(weights, weight)
            })
        };
        self.change_text(
            |text_box| {
                let style = &mut text_box.style;
                family.clone_into(&mut style.font_family);
                style.weight = nearest(style.weight);
                // Without a selection, the font of the whole box.
                text_box.clear_spans(|span| {
                    span.font_family = None;
                    span.weight = None;
                });
            },
            |span, style| {
                span.font_family = Some(family.to_string());
                span.weight = Some(nearest(span.weight.unwrap_or(style.weight)));
            },
        );
    }

    /// A weight was chosen (100–900).
    pub fn editor_set_weight(&mut self, weight: i32) {
        let weight = weight.clamp(100, 900) as u16;
        self.change_text(
            |text_box| {
                text_box.style.weight = weight;
                text_box.clear_spans(|span| span.weight = None);
            },
            |span, _| span.weight = Some(weight),
        );
    }

    /// The font list: bundled families first, then the system's, filtered
    /// by the search box.
    pub(crate) fn show_editor_fonts(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let query = self.editor.font_query.to_lowercase();
        // Until the fonts are listed, only the bundled ones are offered.
        let names: Vec<&str> = match &self.editor.font_families {
            Some(families) => families.iter().map(|family| family.name.as_str()).collect(),
            None => slide_render::BUNDLED_FAMILIES.to_vec(),
        };
        let fonts: Vec<slint::SharedString> = names
            .into_iter()
            .filter(|family| query.is_empty() || family.to_lowercase().contains(&query))
            .map(Into::into)
            .collect();
        editor.set_fonts(ModelRc::new(VecModel::from(fonts)));
        editor.set_fonts_status(
            if self.editor.loading_fonts {
                "Loading this computer's fonts…"
            } else {
                ""
            }
            .into(),
        );
    }

    /// True if `family` is bundled or installed. Until the fonts are
    /// listed, every family counts as installed.
    pub(crate) fn font_installed(&self, family: &str) -> bool {
        slide_render::is_bundled(family)
            || self.editor.font_families.as_ref().is_none_or(|families| {
                families
                    .iter()
                    .any(|installed| installed.name.eq_ignore_ascii_case(family))
            })
    }

    /// The weights `family` has (a missing font is drawn in the default
    /// one, so it has the default's). `None` until the fonts are listed.
    pub(crate) fn font_weights(&self, family: &str) -> Option<Vec<u16>> {
        let families = self.editor.font_families.as_ref()?;
        let find = |name: &str| {
            families
                .iter()
                .find(|installed| installed.name.eq_ignore_ascii_case(name))
                .map(|installed| installed.weights.clone())
        };
        find(family).or_else(|| find(slide_render::DEFAULT_FAMILY))
    }

    /// The family a box is drawn in: its own, or the default if missing.
    pub(crate) fn drawn_family(&self, family: &str) -> String {
        if self.font_installed(family) {
            family.to_string()
        } else {
            slide_render::DEFAULT_FAMILY.to_string()
        }
    }
}
