//! What should be on screen: which slide is live, and whether it is cleared
//! or blacked out, everywhere or on one display (ADR-0068).
//!
//! Pure state with no windowing, GPU or socket code, so every command's
//! behavior is easy to test. Commands come from the protocol (the operator,
//! later remotes) and from keys on the output windows.

use protocol::{Command, LiveState};

/// The live state for a presentation: its slides (which of them can go
/// live) and what is live.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Show {
    /// For each slide, whether it can go live. Disabled slides (ADR-0019)
    /// are skipped by Next and Previous and can't be gone to.
    enabled: Vec<bool>,
    live: LiveState,
    /// Displays blacked out on their own (by label), and displays brought
    /// back while every output is black (ADR-0068).
    blacked: Vec<String>,
    unblacked: Vec<String>,
}

impl Show {
    /// A new presentation (`enabled`: one entry per slide): nothing is live
    /// until a slide is chosen. Clear and black stay as they were, so a
    /// blacked-out screen stays black.
    pub fn load(&mut self, enabled: Vec<bool>) {
        self.enabled = enabled;
        self.live.slide = None;
    }

    /// An edited version of the same presentation: the live slide stays if
    /// it still exists (even if it was just disabled: it stays on screen
    /// until the next move); otherwise nothing is live.
    pub fn update(&mut self, enabled: Vec<bool>) {
        self.enabled = enabled;
        if self
            .live
            .slide
            .is_some_and(|index| index >= self.enabled.len())
        {
            self.live.slide = None;
        }
    }

    fn can_go_live(&self, index: usize) -> bool {
        self.enabled.get(index).copied().unwrap_or(false)
    }

    /// The first slide after `index` (from the start with `None`) that can
    /// go live.
    fn next_after(&self, index: Option<usize>) -> Option<usize> {
        let start = index.map_or(0, |index| index + 1);
        (start..self.enabled.len()).find(|index| self.can_go_live(*index))
    }

    /// The last slide before `index` that can go live.
    fn previous_before(&self, index: usize) -> Option<usize> {
        (0..index.min(self.enabled.len()))
            .rev()
            .find(|index| self.can_go_live(*index))
    }

    /// What is live.
    pub fn live(&self) -> LiveState {
        self.live
    }

    /// Whether display `label` is blacked out on its own (with
    /// `SetDisplayBlack`), whatever the others show.
    pub fn display_black(&self, label: &str) -> bool {
        let named = |list: &[String]| list.iter().any(|known| known == label);
        named(&self.blacked) || (self.live.black && !named(&self.unblacked))
    }

    /// Applies a live-control command. Returns true if the live state
    /// changed. Commands that aren't about live control are ignored.
    pub fn apply(&mut self, command: &Command) -> bool {
        let before = self.live;
        match command {
            Command::GoToSlide { index } => {
                if self.can_go_live(*index) {
                    self.show_slide(*index);
                }
            }
            // At the last (or first) slide that can go live, Next (or
            // Previous) shows it again, which turns clear and black off.
            Command::Next => match self.next_after(self.live.slide) {
                Some(next) => self.show_slide(next),
                None => {
                    if let Some(current) = self.live.slide {
                        self.show_slide(current);
                    }
                }
            },
            Command::Previous => {
                if let Some(current) = self.live.slide {
                    let previous = self.previous_before(current).unwrap_or(current);
                    self.show_slide(previous);
                }
            }
            Command::SetClear { on } => self.live.clear = *on,
            Command::SetBlack { on } => {
                self.live.black = *on;
                self.blacked.clear();
                self.unblacked.clear();
            }
            Command::SetDisplayBlack { display, on } => {
                let changed = self.display_black(display) != *on;
                self.blacked.retain(|known| known != display);
                self.unblacked.retain(|known| known != display);
                if *on {
                    self.blacked.push(display.clone());
                } else if self.live.black {
                    self.unblacked.push(display.clone());
                }
                return changed;
            }
            Command::LoadPresentation { .. }
            | Command::UpdatePresentation { .. }
            | Command::AddDisplay { .. }
            | Command::ConfirmDisplay { .. }
            | Command::RemoveDisplay { .. }
            | Command::HighlightDisplay { .. }
            | Command::SetScreens { .. }
            | Command::MediaChanged { .. }
            | Command::SetDebugOverlay { .. }
            | Command::SetAudioOutput { .. }
            | Command::SetOutputLevel { .. }
            | Command::SetSlideLevel { .. }
            // Props are kept by `props::Props` (ADR-0069).
            | Command::ShowProp { .. }
            | Command::HideProp { .. }
            | Command::HideAllProps
            // Screens' classes are changed by `classes` (ADR-0070).
            | Command::SetClassText { .. }
            | Command::SetClassHidden { .. }
            | Command::Shutdown => {}
        }
        self.live != before
    }

    fn show_slide(&mut self, index: usize) {
        self.blacked.clear();
        self.unblacked.clear();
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
        let current = self.live.slide;
        let first = current.or_else(|| self.next_after(None));
        let next = first.and_then(|first| self.next_after(Some(first)));
        let previous = current.and_then(|current| self.previous_before(current));
        [first, next, previous].into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display_black(display: &str, on: bool) -> Command {
        Command::SetDisplayBlack {
            display: display.into(),
            on,
        }
    }

    #[test]
    fn one_display_can_be_blacked_out_and_back() {
        let mut show = loaded(3);
        show.apply(&Command::GoToSlide { index: 0 });
        assert!(show.apply(&display_black("Front", true)));
        assert!(show.display_black("Front"));
        assert!(
            !show.display_black("Back"),
            "the others still show the slide"
        );
        assert!(!show.apply(&display_black("Front", true)), "already black");
        assert!(show.apply(&display_black("Front", false)));
        assert!(!show.display_black("Front"));
        // Black everywhere, then one display brought back.
        show.apply(&Command::SetBlack { on: true });
        show.apply(&display_black("Front", false));
        assert!(!show.display_black("Front"));
        assert!(show.display_black("Back"));
        // Moving to a slide turns all black off, as before.
        show.apply(&display_black("Back", true));
        show.apply(&Command::Next);
        assert!(!show.display_black("Back"));
    }

    fn loaded(count: usize) -> Show {
        let mut show = Show::default();
        show.load(vec![true; count]);
        show
    }

    /// Slides 1 and 3 of 5 are disabled.
    fn with_disabled() -> Show {
        let mut show = Show::default();
        show.load(vec![true, false, true, false, true]);
        show
    }

    #[test]
    fn next_and_previous_skip_disabled_slides() {
        let mut show = with_disabled();
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(0));
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(2));
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(4));
        assert!(
            !show.apply(&Command::Next),
            "the last slide that can go live"
        );
        show.apply(&Command::Previous);
        assert_eq!(show.live().slide, Some(2));
    }

    #[test]
    fn disabled_slides_cant_be_gone_to() {
        let mut show = with_disabled();
        assert!(!show.apply(&Command::GoToSlide { index: 1 }));
        assert_eq!(show.live().slide, None);
        // Nothing before the first slide that can go live.
        let mut show = Show::default();
        show.load(vec![false, true]);
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(1));
        assert!(!show.apply(&Command::Previous));
    }

    #[test]
    fn a_live_slide_that_gets_disabled_stays_on_screen() {
        let mut show = loaded(3);
        show.apply(&Command::GoToSlide { index: 1 });
        show.update(vec![true, false, true]);
        assert_eq!(show.live().slide, Some(1));
        show.apply(&Command::Next);
        assert_eq!(show.live().slide, Some(2));
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [2, 0]);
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
        show.load(vec![true; 5]);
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
        show.update(vec![true; 5]);
        assert_eq!(
            show.live(),
            LiveState {
                slide: Some(2),
                clear: true,
                black: false
            }
        );
        show.update(vec![true; 2]);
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
