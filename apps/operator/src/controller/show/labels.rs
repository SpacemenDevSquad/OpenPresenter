//! Section labels on slides (ADR-0005): "Verse 1", "Chorus" and a color.
//! Consecutive slides of a deck with the same label form a section; the
//! first slide shows the label and every slide shows the color, in the
//! Show grid and the editor's slide list. Labels never reach the screen.
//!
//! Set by right-clicking slides (Set Label… / Remove Label, on the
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
    // Right-click: Set Label… and Remove Label
    // ---------------------------------------------------------------------

    /// Set Label… on `targets`: opens the dialog with the first slide's
    /// label (or an empty one in the default color).
    pub(crate) fn open_label_dialog(&mut self, targets: Vec<usize>) {
        let Some(first) = targets.first() else {
            return;
        };
        let label = self.shown_slide_label(*first);
        let (name, color) = match label {
            Some(label) => (label.name, label.color),
            None => (String::new(), SlideLabel::DEFAULT_COLOR),
        };
        self.label_edit = Some((targets, color));
        if let Some(ui) = self.ui.upgrade() {
            let label_dialog = ui.global::<ui::LabelDialog>();
            label_dialog.set_name(name.into());
            label_dialog.set_color(to_slint_color(color));
            label_dialog.set_hex(color.to_hex().into());
            label_dialog.set_open(true);
        }
    }

    /// A color picked on the label dialog's wheel.
    pub fn label_dialog_color_picked(&mut self, color: slint::Color) {
        self.set_label_dialog_color(Color::rgba(
            color.red(),
            color.green(),
            color.blue(),
            color.alpha(),
        ));
    }

    /// The label dialog's hex box changed: used once it is a whole color.
    pub fn label_dialog_hex_typed(&mut self, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.set_label_dialog_color(color);
        }
    }

    fn set_label_dialog_color(&mut self, color: Color) {
        if let Some((_, chosen)) = &mut self.label_edit {
            *chosen = color;
            if let Some(ui) = self.ui.upgrade() {
                let label_dialog = ui.global::<ui::LabelDialog>();
                label_dialog.set_color(to_slint_color(color));
                label_dialog.set_hex(color.to_hex().into());
            }
        }
    }

    /// The label dialog's OK (true) or Cancel (false). An empty label
    /// removes it.
    pub fn label_dialog_answer(&mut self, ok: bool) {
        let edit = self.label_edit.take();
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let label_dialog = ui.global::<ui::LabelDialog>();
        label_dialog.set_open(false);
        let Some((targets, color)) = edit.filter(|_| ok) else {
            return;
        };
        let name = label_dialog.get_name().trim().to_string();
        let label = (!name.is_empty()).then_some(SlideLabel { name, color });
        self.set_slide_labels(&targets, label);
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
        self.set_slide_labels(&[index], Some(SlideLabel { name, color }));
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
