//! The size, transition and song details of the presentation being edited.

use crate::controller::Controller;
use crate::controller::editor::opening::OVERLAYS_TAB;
use crate::controller::settings::transitions::{ShownTransition, TransitionChange};
use crate::ui;
use crate::ui::Editor;
use model::SlideSize;
use slint::ComponentHandle;

impl Controller {
    /// True while the Overlays tab is open (the menus' Undo and Delete then
    /// act on the prop or theme).
    pub(crate) fn editing_overlays(&self) -> bool {
        self.editor.overlays_mode
            && self
                .ui
                .upgrade()
                .is_some_and(|ui| ui.global::<ui::Navigation>().get_current_tab() == OVERLAYS_TAB)
    }

    /// The Deck tab's slide size ([`SlideSize::PRESETS`] index): the
    /// edited deck's slides are scaled to it.
    pub fn editor_set_slide_size(&mut self, preset: usize) {
        let Some((_, size)) = SlideSize::PRESETS.get(preset).copied() else {
            return;
        };
        self.end_typing();
        let Some((slides, slide_size, _)) = self.editor_deck_mut() else {
            return;
        };
        let from = *slide_size;
        if from == size {
            return;
        }
        tracing::info!(
            width = size.width,
            height = size.height,
            "changed a deck's slide size"
        );
        *slides = slides
            .iter()
            .map(|slide| slide.scaled(from, size))
            .collect();
        *slide_size = size;
        self.save_edits();
        // Every thumbnail of the deck changes; this also refreshes the
        // editor.
        self.show_grid();
        if self.viewing.is_none() {
            self.show_preview();
        }
    }

    /// The Deck tab's transition was changed (ADR-0005).
    pub fn editor_change_transition(&mut self, change: TransitionChange) {
        let Some((_, _, transition)) = self.editor_deck_mut() else {
            return;
        };
        if change.apply(transition) {
            self.save_edits();
        }
        self.show_editor_deck();
    }

    /// A new name was typed for the edited deck: the playlist item's, or
    /// the library deck's. An empty name keeps the old one.
    pub fn editor_rename_deck(&mut self, title: &str) {
        let title = title.trim();
        if !title.is_empty() && !self.editor.overlays_mode {
            match (&self.viewing, self.editor_deck_index()) {
                (Some((id, deck)), _) if deck.title != title => {
                    let id = *id;
                    self.apply_deck_rename(id, title);
                }
                (None, Some(item)) => self.apply_item_rename(item, title),
                _ => {}
            }
        }
        self.show_editor_deck();
    }

    /// A song detail was typed into the Deck tab: 0 author, 1 copyright,
    /// 2 CCLI number (anything that isn't a number clears it).
    pub fn editor_set_deck_info(&mut self, field: i32, text: &str) {
        let text = text.trim();
        let Some(info) = self.editor_deck_info_mut() else {
            return;
        };
        let mut changed = info.clone();
        match field {
            0 => changed.author = text.to_string(),
            1 => changed.copyright = text.to_string(),
            2 => changed.ccli_number = text.parse().ok().filter(|number| *number > 0),
            _ => return,
        }
        if *info != changed {
            *info = changed;
            self.save_edits();
        }
        self.show_editor_deck();
    }

    /// The edited deck's song details, to change them.
    fn editor_deck_info_mut(&mut self) -> Option<&mut model::DeckInfo> {
        let item = self.editor_deck_index();
        match &mut self.viewing {
            Some((_, deck)) => Some(&mut deck.info),
            None => Some(&mut self.presentation.items.get_mut(item?)?.info),
        }
    }

    /// Shows the edited deck's settings on the Deck tab.
    pub(crate) fn show_editor_deck(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let (title, size, transition, info) = match (&self.viewing, self.editor_deck_index()) {
            (Some((_, deck)), _) => (
                deck.title.clone(),
                deck.slide_size,
                deck.transition,
                deck.info.clone(),
            ),
            (None, Some(item)) => {
                let item = &self.presentation.items[item];
                (
                    item.title.clone(),
                    item.slide_size,
                    item.transition,
                    item.info.clone(),
                )
            }
            (None, None) => (
                String::new(),
                SlideSize::default(),
                model::Transition::default(),
                model::DeckInfo::default(),
            ),
        };
        editor.set_deck_author(info.author.into());
        editor.set_deck_copyright(info.copyright.into());
        editor.set_deck_ccli(
            info.ccli_number
                .map(|number| number.to_string())
                .unwrap_or_default()
                .into(),
        );
        editor.set_deck_title(title.into());
        editor.set_slide_size_index(crate::controller::settings::deck_defaults::preset_index(
            size,
        ));
        let shown = ShownTransition::of(&transition);
        editor.set_deck_transition(shown.kind);
        editor.set_deck_transition_time(shown.time.into());
        editor.set_deck_direction(shown.direction);
    }
}

/// A time of `milliseconds` stepped by `step` tenths of a second (from the
/// nearest tenth), kept between none and the longest fade.
pub(crate) fn stepped_fade(milliseconds: u32, step: i32) -> u32 {
    let tenths = i64::from((milliseconds + 50) / 100) + i64::from(step);
    (tenths * 100).clamp(0, i64::from(model::MAX_FADE_MS)) as u32
}

/// A whole number of 0 or more typed into a field.
pub(crate) fn parse_count(text: &str) -> Option<i32> {
    text.trim().parse::<i32>().ok().filter(|count| *count >= 0)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/deck_settings.rs"]
mod tests;
