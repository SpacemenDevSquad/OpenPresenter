//! Section labels on slides (ADR-0005): "Verse 1", "Chorus" and a color.
//! Consecutive slides of a deck with the same label form a section; the
//! first slide shows the label and every slide shows the color, in the
//! Show grid and the editor's slide list. Labels never reach the screen.
//!
//! Set by right-clicking slides (Set Label / Remove Label, on the
//! selection), or in the field at the top of the editor's Slide tab, which
//! changes only the slide being edited.

use crate::controller::Controller;
use crate::controller::editor::colors::to_slint_color;
use crate::controller::show::slides::changes::locate_slide;
use crate::ui;
use crate::ui::Editor;
use model::{Color, Slide, SlideLabel};
use slint::ComponentHandle;

impl Controller {
    // ---------------------------------------------------------------------
    // Right-click: Set Label
    // ---------------------------------------------------------------------

    /// New Label… on `targets`: opens the pop-out with the first slide's
    /// label (or an empty one in the default color).
    pub(crate) fn open_new_label(&mut self, targets: Vec<usize>) {
        let Some(first) = targets.first() else {
            return;
        };
        let label = self.shown_slide_label(*first).unwrap_or(SlideLabel {
            name: String::new(),
            color: SlideLabel::DEFAULT_COLOR,
        });
        self.label_edit = Some((targets, label.color));
        if let Some(ui) = self.ui.upgrade() {
            let labels = ui.global::<ui::SlideLabels>();
            labels.set_name(label.name.into());
            labels.set_color(to_slint_color(label.color));
            labels.set_hex(label.color.to_hex().into());
            labels.set_serial(labels.get_serial() + 1);
        }
    }

    /// A color picked in the pop-out.
    pub fn new_label_color_picked(&mut self, color: slint::Color) {
        self.set_new_label_color(Color::rgba(
            color.red(),
            color.green(),
            color.blue(),
            color.alpha(),
        ));
    }

    /// The pop-out's hex box changed: used once it is a whole color.
    pub fn new_label_hex_typed(&mut self, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.set_new_label_color(color);
        }
    }

    fn set_new_label_color(&mut self, color: Color) {
        if let Some((_, chosen)) = &mut self.label_edit {
            *chosen = color;
            if let Some(ui) = self.ui.upgrade() {
                let labels = ui.global::<ui::SlideLabels>();
                labels.set_color(to_slint_color(color));
                labels.set_hex(color.to_hex().into());
            }
        }
    }

    /// The pop-out's Add Label.
    pub fn add_new_label(&mut self) {
        let Some((targets, color)) = self.label_edit.take() else {
            return;
        };
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let name = ui.global::<ui::SlideLabels>().get_name().trim().to_string();
        if !name.is_empty() {
            self.use_label(&targets, SlideLabel { name, color });
        }
    }

    /// Set Label → the recent label at `place`, on `targets`.
    pub(crate) fn set_recent_label(&mut self, targets: &[usize], place: usize) {
        if let Some(label) = self.recent_labels.get(place).cloned() {
            self.use_label(targets, label);
        }
    }

    fn use_label(&mut self, targets: &[usize], label: SlideLabel) {
        self.remember_label(&label);
        self.set_slide_labels(targets, Some(label));
    }

    /// Sets (or with `None` removes) the label of the slides at `indices`
    /// of what the grid shows, and saves.
    pub(crate) fn set_slide_labels(&mut self, indices: &[usize], label: Option<SlideLabel>) {
        let mut changed = false;
        for &index in indices {
            if let Some(slide) = self.shown_slide_mut(index)
                && slide.label != label
            {
                slide.label = label.clone();
                changed = true;
            }
        }
        if !changed {
            return;
        }
        match &self.viewing {
            Some(_) => {
                self.save_viewed_deck();
                self.show_grid();
            }
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
                self.presentation_changed();
            }
        }
    }

    // ---------------------------------------------------------------------
    // The editor's label field (this slide only)
    // ---------------------------------------------------------------------

    /// The label text was typed (applied on Enter or when the field is
    /// left). An empty label removes it.
    pub fn editor_set_label_name(&mut self, text: &str) {
        let Some(index) = self.editor_current_slide() else {
            return;
        };
        let name = text.trim().to_string();
        let current = self.shown_slide_label(index);
        let label = (!name.is_empty()).then(|| SlideLabel {
            name,
            color: current
                .as_ref()
                .map_or(SlideLabel::DEFAULT_COLOR, |label| label.color),
        });
        // Leaving the field without a change isn't using the label.
        if let Some(label) = &label
            && current.as_ref() != Some(label)
        {
            self.remember_label(label);
        }
        self.set_slide_labels(&[index], label);
        self.show_editor_label();
    }

    /// A color picked for this slide's label on the wheel.
    pub fn editor_set_label_color(&mut self, color: slint::Color) {
        self.apply_editor_label_color(Color::rgba(
            color.red(),
            color.green(),
            color.blue(),
            color.alpha(),
        ));
    }

    /// The label color's hex box changed: used once it is a whole color.
    pub fn editor_set_label_hex(&mut self, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.apply_editor_label_color(color);
        }
    }

    /// A slide without a label gets one with no text: just the color.
    fn apply_editor_label_color(&mut self, color: Color) {
        let Some(index) = self.editor_current_slide() else {
            return;
        };
        let name = self
            .shown_slide_label(index)
            .map(|label| label.name)
            .unwrap_or_default();
        let label = SlideLabel { name, color };
        self.recolor_recent_label(&label);
        self.set_slide_labels(&[index], Some(label));
        self.show_editor_label();
    }

    /// Shows the edited slide's label in the editor's field.
    pub(crate) fn show_editor_label(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let label = self
            .editor_current_slide()
            .and_then(|index| self.shown_slide_label(index));
        match label {
            Some(label) => {
                editor.set_slide_label(label.name.into());
                editor.set_slide_label_color(to_slint_color(label.color));
                editor.set_slide_label_hex(label.color.to_hex().into());
            }
            None => {
                editor.set_slide_label(Default::default());
                editor.set_slide_label_color(slint::Color::from_argb_u8(0, 0, 0, 0));
                editor.set_slide_label_hex(Default::default());
            }
        }
    }

    // ---------------------------------------------------------------------
    // Finding slides
    // ---------------------------------------------------------------------

    fn shown_slide_label(&self, index: usize) -> Option<SlideLabel> {
        match &self.viewing {
            Some((_, deck)) => deck.slides.get(index)?.label.clone(),
            None => self.presentation.slides().nth(index)?.label.clone(),
        }
    }

    pub(crate) fn shown_slide_mut(&mut self, index: usize) -> Option<&mut Slide> {
        match &mut self.viewing {
            Some((_, deck)) => deck.slides.get_mut(index),
            None => {
                let (item, slide) = locate_slide(&self.presentation.items, index)?;
                self.presentation.items[item].slides.get_mut(slide)
            }
        }
    }
}
