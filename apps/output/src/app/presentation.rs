//! The presentation, and the screens and fades it is shown with.

use crate::app::running::{Output, Running};
use model::{Presentation, Slide};
use protocol::Event;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a fade to black (or back from it) takes.
pub(crate) const FADE: Duration = Duration::from_millis(model::DEFAULT_FADE_MS as u64);

/// The screen added displays go on (ADR-0003). Named screens with their own
/// content come later.
pub(crate) const AUDIENCE_SCREEN: &str = "Audience";

impl Running {
    /// Each display's screen changed (ADR-0010): every image is drawn
    /// again, and each output cuts to its new look once it is ready.
    pub(crate) fn set_screens(&mut self, screens: Vec<protocol::DisplayScreen>) {
        self.sent_screens = screens;
        self.build_looks();
    }

    /// Builds each display's look from its screen, with the changes macros
    /// made to classes (ADR-0014), then draws every image again.
    pub(crate) fn build_looks(&mut self) {
        let old_looks = std::mem::take(&mut self.looks);
        let old_look_of = std::mem::take(&mut self.look_of);
        for protocol::DisplayScreen { display, screen } in &self.sent_screens {
            let mut screen = self.class_changes.apply(screen);
            if let Some(slide) = self.with_live_texts(&screen.slide) {
                screen.slide = slide;
            }
            let display = display.clone();
            let look = match self.looks.iter().position(|look| **look == screen) {
                Some(look) => look,
                None => {
                    self.looks.push(Arc::new(screen));
                    self.looks.len() - 1
                }
            };
            self.look_of.insert(display, look);
        }
        tracing::debug!(
            displays = self.look_of.len(),
            screens = self.looks.len(),
            "display screens changed"
        );
        // Only what changed is drawn again: with the same displays on the
        // same looks, a look whose screen is unchanged keeps its images
        // (a timer's text changes every second, ADR-0014, and other
        // displays mustn't redraw for it). Otherwise everything is.
        let same_places = old_look_of == self.look_of && old_looks.len() == self.looks.len();
        let changed: Vec<usize> = (0..self.looks.len())
            .filter(|look| !same_places || old_looks.get(*look) != self.looks.get(*look))
            .collect();
        if same_places && changed.is_empty() {
            return;
        }
        if same_places {
            // Queued drawings stay wanted (no new generation); one of a
            // changed look drawn from its old screen is dropped when it
            // arrives (see `slide_finished`).
            self.textures
                .retain(|(_, _, _, look), _| look.is_none_or(|look| !changed.contains(&look)));
            self.pending
                .retain(|(_, _, _, look)| look.is_none_or(|look| !changed.contains(&look)));
        } else {
            self.textures.clear();
            self.pending.clear();
            self.generation += 1;
        }
        for output in &mut self.outputs {
            let look = self.look_of.get(&output.label).copied();
            if !same_places || look.is_some_and(|look| changed.contains(&look)) {
                output.showing = None;
            }
        }
        self.refresh_live_pool();
        self.update(Instant::now());
    }

    /// How far the running transition is on display `label`, at the
    /// slide's time. 1.0 when none is running.
    pub(crate) fn fade_amount(&self, output: &Output, now: Instant) -> f32 {
        output
            .transition
            .map_or(1.0, |transition| transition.amount(now))
    }

    /// The size and look an output's images are drawn at.
    pub(crate) fn view_of(&self, output: &Output) -> ((u32, u32), Option<usize>) {
        (
            output.surface.size(),
            self.look_of.get(&output.label).copied(),
        )
    }

    /// What a Song info text box shows while slide `index` is live
    /// (ADR-0010): its deck's details and the license number.
    pub(crate) fn song_info_at(&self, index: usize) -> String {
        self.presentation.song_info_at(index, self.ccli_license)
    }

    /// The church's CCLI license number changed (ADR-0010): slides are
    /// drawn again, as for an edit (an output showing one cuts to it), and
    /// props follow.
    pub(crate) fn set_ccli_license(&mut self, number: Option<u32>) {
        if self.ccli_license == number {
            return;
        }
        self.ccli_license = number;
        self.presentation_version += 1;
        self.textures.clear();
        self.pending.clear();
        self.update(Instant::now());
    }

    /// Loads a new presentation (nothing live), or with `keep_live` an
    /// edited version of the same one (the live slide stays if it still
    /// exists; its image is redrawn and cut to, without a transition).
    pub(crate) fn set_presentation(
        &mut self,
        name: String,
        presentation: Presentation,
        keep_live: bool,
    ) {
        let slides: Vec<Slide> = presentation.slides().cloned().collect();
        tracing::info!(name = %name, slides = slides.len(), keep_live, "presentation loaded");
        let enabled: Vec<bool> = slides.iter().map(|slide| !slide.disabled).collect();
        if keep_live {
            self.show.update(enabled);
        } else {
            self.show.load(enabled);
        }
        self.slide_sizes = presentation
            .slides_with_decks()
            .map(|(_, deck)| deck.slide_size)
            .collect();
        self.transitions = presentation
            .slides_with_decks()
            .map(|(slide, deck)| slide.transition_into(deck.transition))
            .collect();
        self.presentation_version += 1;
        if !keep_live {
            self.loaded_version = self.presentation_version;
        }
        // Images of the old presentation are useless now.
        self.textures.clear();
        self.pending.clear();
        self.presentation_name = name.clone();
        self.presentation = presentation.clone();
        // With what macros changed by class (ADR-0014), and timers and the
        // time filled in (ADR-0010).
        self.slides = self.shown_slides();
        self.refresh_live_pool();
        self.broadcast(Event::PresentationChanged { name, presentation });
        self.broadcast(Event::LiveChanged(self.show.live()));
        self.update(Instant::now());
    }
}
