//! Slide actions (ADR-0005): when a different slide goes live, it runs its
//! macros, shows or hides its props, and starts, stops or resets its timers.
//!
//! Each action finds its macro, prop or timer by the random key this
//! library gave it ([`database::Keyed`]). In another library the key is
//! nobody's, so a playlist brought from another computer does nothing
//! rather than set off something else.

use crate::controller::Controller;
use crate::controller::show::slides::changes::locate_slide;
use database::Keyed;
use macros::runner::actions::{Action, TimerDoes};
use model::{SlideAction, TimerAction};

impl Controller {
    /// The live slide changed: if it is a different slide than before, its
    /// actions run, in order. Clicking the live slide again, or editing it,
    /// does nothing.
    pub(crate) fn live_slide_moved(&mut self) {
        // A duplicated, pasted or split slide still has its original's
        // tag until it is given its own, and is a different slide.
        model::retag_copies(&mut self.presentation);
        let (tag, actions) = went_live(
            &self.presentation.items,
            self.live.slide,
            self.live_slide_tag,
        );
        self.live_slide_tag = tag;
        for action in actions {
            self.run_slide_action(&action);
        }
    }

    /// Notes which slide is live, without running anything (the operator
    /// took over what was already on screen).
    pub(crate) fn note_live_slide(&mut self) {
        self.live_slide_tag = went_live(&self.presentation.items, self.live.slide, None).0;
    }

    fn run_slide_action(&mut self, action: &SlideAction) {
        let kind = match action {
            SlideAction::Macro { .. } => Keyed::Macro,
            SlideAction::Prop { .. } => Keyed::Prop,
            SlideAction::Timer { .. } => Keyed::Timer,
        };
        let found = self
            .database()
            .map(|database| database.id_for_key(kind, action.key()));
        let id = match found {
            Some(Ok(Some(id))) => id,
            Some(Ok(None)) => {
                tracing::info!(name = action.name(), "a slide action's item isn't here");
                return;
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "couldn't find a slide action's item");
                return;
            }
            None => return,
        };
        match action {
            SlideAction::Macro { .. } => self.run_from_button(id),
            SlideAction::Prop { show: true, .. } => self.perform(Action::ShowProp {
                prop: Some(id),
                display: None,
            }),
            SlideAction::Prop { show: false, .. } => self.perform(Action::HideProp {
                prop: Some(id),
                display: None,
            }),
            SlideAction::Timer { does, .. } => self.timer_action(
                id,
                match does {
                    TimerAction::Start => TimerDoes::Start,
                    TimerAction::Stop => TimerDoes::Stop,
                    TimerAction::Reset => TimerDoes::Reset,
                },
            ),
        }
    }
}

/// The tag of slide `live` (numbered across `items`), and its actions if
/// it isn't the slide tagged `before`.
pub(crate) fn went_live(
    items: &[model::Item],
    live: Option<usize>,
    before: Option<u64>,
) -> (Option<u64>, Vec<SlideAction>) {
    let slide = live.and_then(|index| {
        let (item, slide) = locate_slide(items, index)?;
        items[item].slides.get(slide)
    });
    let tag = slide.map(|slide| slide.tag.raw());
    match slide {
        Some(slide) if tag != before => (tag, slide.actions.clone()),
        _ => (tag, Vec::new()),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/macros/slide_actions.rs"]
mod tests;
