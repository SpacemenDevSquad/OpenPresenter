//! What should be on screen: which slide is live, and whether it is cleared
//! or blacked out.
//!
//! Pure state with no windowing, GPU or socket code, so every command's
//! behavior is easy to test. Commands come from the protocol (the operator,
//! later remotes) and from keys on the output windows.

use protocol::{Command, LiveState};

/// The live state for a presentation with a known number of slides.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Show {
    slide_count: usize,
    live: LiveState,
}

impl Show {
    /// A new presentation: nothing is live until a slide is chosen. Clear
    /// and black stay as they were, so a blacked-out screen stays black.
    pub fn load(&mut self, slide_count: usize) {
        self.slide_count = slide_count;
        self.live.slide = None;
    }

    /// An edited version of the same presentation: the live slide stays if
    /// it still exists; otherwise nothing is live.
    pub fn update(&mut self, slide_count: usize) {
        self.slide_count = slide_count;
        if self.live.slide.is_some_and(|index| index >= slide_count) {
            self.live.slide = None;
        }
    }

    /// What is live.
    pub fn live(&self) -> LiveState {
        self.live
    }

    /// Applies a live-control command. Returns true if the live state
    /// changed. Commands that aren't about live control are ignored.
    pub fn apply(&mut self, command: &Command) -> bool {
        let before = self.live;
        match command {
            Command::GoToSlide { index } => {
                if *index < self.slide_count {
                    self.show_slide(*index);
                }
            }
            Command::Next => {
                let next = match self.live.slide {
                    None => 0,
                    Some(current) => (current + 1).min(self.slide_count.saturating_sub(1)),
                };
                if self.slide_count > 0 {
                    self.show_slide(next);
                }
            }
            Command::Previous => {
                if let Some(current) = self.live.slide {
                    self.show_slide(current.saturating_sub(1));
                }
            }
            Command::SetClear { on } => self.live.clear = *on,
            Command::SetBlack { on } => self.live.black = *on,
            Command::LoadPresentation { .. }
            | Command::UpdatePresentation { .. }
            | Command::AddDisplay { .. }
            | Command::ConfirmDisplay { .. }
            | Command::RemoveDisplay { .. }
            | Command::HighlightDisplay { .. }
            | Command::Shutdown => {}
        }
        self.live != before
    }

    fn show_slide(&mut self, index: usize) {
        self.live = LiveState {
            slide: Some(index),
            clear: false,
            black: false,
        };
    }

    /// Slides worth having drawn ahead of time, most urgent first: the live
    /// one, then the next, then the previous. Before anything is live, the
    /// first slide (where "next" goes).
    pub fn slides_to_prepare(&self) -> impl Iterator<Item = usize> + use<> {
        let count = self.slide_count;
        let current = self.live.slide;
        let first = current.unwrap_or(0);
        let next = current.map_or(1, |index| index + 1);
        let previous = current.and_then(|index| index.checked_sub(1));
        [Some(first), Some(next), previous]
            .into_iter()
            .flatten()
            .filter(move |index| *index < count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(count: usize) -> Show {
        let mut show = Show::default();
        show.load(count);
        show
    }

    #[test]
    fn nothing_is_live_after_loading() {
        let show = loaded(3);
        assert_eq!(show.live(), LiveState::default());
        assert_eq!(show.live().visible_slide(), None);
    }

    #[test]
    fn next_starts_at_the_first_slide_and_stops_at_the_last() {
        let mut show = loaded(2);
        assert!(show.apply(&Command::Next));
        assert_eq!(show.live().slide, Some(0));
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(1));
        assert!(!show.apply(&Command::Next), "already on the last slide");
        assert_eq!(show.live().slide, Some(1));
    }

    #[test]
    fn previous_stops_at_the_first_slide_and_needs_a_live_slide() {
        let mut show = loaded(3);
        assert!(!show.apply(&Command::Previous));
        show.apply(&Command::GoToSlide { index: 1 });
        show.apply(&Command::Previous);
        assert_eq!(show.live().slide, Some(0));
        assert!(!show.apply(&Command::Previous));
    }

    #[test]
    fn go_to_ignores_slides_that_dont_exist() {
        let mut show = loaded(2);
        assert!(!show.apply(&Command::GoToSlide { index: 5 }));
        assert!(show.apply(&Command::GoToSlide { index: 1 }));
        assert_eq!(show.live().visible_slide(), Some(1));
    }

    #[test]
    fn choosing_a_slide_turns_clear_and_black_off() {
        let mut show = loaded(3);
        show.apply(&Command::GoToSlide { index: 0 });
        show.apply(&Command::SetBlack { on: true });
        show.apply(&Command::SetClear { on: true });
        assert_eq!(show.live().visible_slide(), None);
        show.apply(&Command::Next);
        assert_eq!(
            show.live(),
            LiveState {
                slide: Some(1),
                clear: false,
                black: false
            }
        );
    }

    #[test]
    fn set_commands_are_safe_to_repeat() {
        let mut show = loaded(1);
        assert!(show.apply(&Command::SetBlack { on: true }));
        assert!(!show.apply(&Command::SetBlack { on: true }));
        assert!(show.apply(&Command::SetBlack { on: false }));
    }

    #[test]
    fn black_survives_loading_a_new_presentation() {
        let mut show = loaded(3);
        show.apply(&Command::GoToSlide { index: 2 });
        show.apply(&Command::SetBlack { on: true });
        show.load(5);
        assert_eq!(
            show.live(),
            LiveState {
                slide: None,
                clear: false,
                black: true
            }
        );
    }

    #[test]
    fn updating_keeps_the_live_slide_if_it_still_exists() {
        let mut show = loaded(3);
        show.apply(&Command::GoToSlide { index: 2 });
        show.apply(&Command::SetClear { on: true });
        show.update(5);
        assert_eq!(
            show.live(),
            LiveState {
                slide: Some(2),
                clear: true,
                black: false
            }
        );
        show.update(2);
        assert_eq!(show.live().slide, None, "slide 2 no longer exists");
    }

    #[test]
    fn an_empty_presentation_ignores_navigation() {
        let mut show = loaded(0);
        assert!(!show.apply(&Command::Next));
        assert!(!show.apply(&Command::GoToSlide { index: 0 }));
        assert_eq!(show.slides_to_prepare().count(), 0);
    }

    #[test]
    fn prepares_the_first_slides_before_anything_is_live() {
        let mut show = loaded(3);
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [0, 1]);
        show.apply(&Command::GoToSlide { index: 1 });
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [1, 2, 0]);
        show.apply(&Command::Next);
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [2, 1]);
    }
}
