//! What should be on screen: which slide is live, and whether it is cleared
//! or blacked out, everywhere or on one display (ADR-0014).
//!
//! Pure state with no windowing, GPU or socket code, so every command's
//! behavior is easy to test. Commands come from the protocol (the operator,
//! later remotes) and from keys on the output windows.

use protocol::{Command, LiveState};

/// The live state for a presentation: its slides (which of them can go
/// live) and what is live.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Show {
    /// For each slide, whether it can go live. Disabled slides (ADR-0005)
    /// are skipped by Next and Previous and can't be gone to.
    enabled: Vec<bool>,
    live: LiveState,
    /// Displays blacked out on their own (by label), and displays brought
    /// back while every output is black (ADR-0014).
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
            | Command::SetCcliLicense { .. }
            | Command::SetAudioOutput { .. }
            | Command::SetVideoDecoder { .. }
            | Command::PopOutPreview { .. }
            | Command::SetPreviewLook { .. }
            | Command::SetDisplaySplits { .. }
            | Command::SetOutputLevel { .. }
            | Command::SetSlideLevel { .. }
            // The live slide's video or sound is the player's (`transport`).
            | Command::SetMediaPaused { .. }
            | Command::SeekMedia { .. }
            // Props are kept by `props::Props` (ADR-0014).
            | Command::ShowProp { .. }
            | Command::HideProp { .. }
            | Command::HideAllProps
            // Screens' classes are changed by `classes` (ADR-0014).
            | Command::SetClassText { .. }
            | Command::SetClassHidden { .. }
            | Command::SetTimerTexts { .. }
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
#[path = "../../tests/unit/slides/show.rs"]
mod tests;
