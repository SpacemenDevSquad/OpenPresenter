//! Going to slides, and telling the output engine about changes.

use crate::controller::Controller;
use crate::controller::show::slides;
use crate::ui;
use crate::ui::SlideData;
use protocol::Command;
use slint::ComponentHandle;
use slint::VecModel;
use std::rc::Rc;

impl Controller {
    /// A slide was clicked. An opened library deck is view only.
    pub fn go_to(&mut self, index: usize) {
        // An arrow key at the last slide changes nothing, so no live slide
        // comes back to clear this; a click mustn't scroll.
        self.follow_live = false;
        if self.viewing.is_none() {
            self.link.send(Command::GoToSlide { index });
        }
    }

    /// Next slide.
    pub fn next(&mut self) {
        self.follow_live = true;
        self.link.send(Command::Next);
    }

    /// Previous slide.
    pub fn previous(&mut self) {
        self.follow_live = true;
        self.link.send(Command::Previous);
    }

    /// Scrolls the Show grid to the live slide: its deck at the top, and
    /// further down if the slide's row would be out of view.
    pub(crate) fn scroll_to_live(&self) {
        if self.viewing.is_some() {
            return;
        }
        let Some(index) = self.live.slide else {
            return;
        };
        if let Some((item_index, position)) =
            slides::changes::locate_slide(&self.presentation.items, index)
        {
            self.scroll_grid_to(item_index, Some(position));
        }
    }

    /// The item model and row that hold slide `index` of the grid.
    pub(crate) fn locate(&self, mut index: usize) -> Option<(&Rc<VecModel<SlideData>>, usize)> {
        for (item, model) in self.shown_items.iter().zip(&self.slide_models) {
            if index < item.slides.len() {
                return Some((model, index));
            }
            index -= item.slides.len();
        }
        None
    }

    pub(crate) fn send_presentation(&self, keep_live: bool) {
        // Mirrors see every edit (ADR-0024).
        self.mirroring_edited();
        let name = self.presentation_name();
        let presentation = self.presentation.clone();
        self.link.send(if keep_live {
            Command::UpdatePresentation { name, presentation }
        } else {
            Command::LoadPresentation { name, presentation }
        });
    }

    /// The presentation changed: rebuilds the grid (unless a library deck
    /// is open), the title and the preview.
    pub(crate) fn presentation_changed(&mut self) {
        if self.viewing.is_none() {
            self.show_grid();
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let count = self.presentation.slide_count();
        let item_count = self.presentation.items.len();
        ui.global::<ui::Playlist>().set_summary(
            format!(
                "{item_count} {} · {count} {}",
                if item_count == 1 { "item" } else { "items" },
                if count == 1 { "slide" } else { "slides" },
            )
            .into(),
        );
        self.show_title();
        self.show_preview();
        self.show_playlist();
        self.send_controls();
        self.playlist_changed_for_remotes();
    }

    pub(crate) fn show_live(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.global::<ui::Show>()
            .set_live_slide(self.live.slide.map_or(-1, |index| index as i32));
        self.show_preview();
        self.send_controls();
    }
}
