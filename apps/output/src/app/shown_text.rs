//! Text that changes on its own while shown: what macros change by class
//! (ADR-0014), and timers and the time of day (ADR-0010). It is filled in
//! on the live presentation's slides, on props and on screens, and only
//! what it changes is drawn again.

use crate::app::content::image::Content;
use crate::app::running::Running;
use crate::slides::live_texts::shows_clock;
use model::Slide;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

impl Running {
    /// `slide` with timers and the time of day filled in, now. `None` if it
    /// shows neither.
    pub(crate) fn with_live_texts(&self, slide: &Slide) -> Option<Slide> {
        self.live_texts.apply_to(slide, jiff::Timestamp::now())
    }

    /// `slide` as it shows now: with what macros changed by class first
    /// (a box given text by class no longer shows a timer), then timers and
    /// the time filled in. `None` if neither changes it.
    pub(crate) fn shown_slide(&self, slide: &Slide) -> Option<Slide> {
        let classed = self.class_changes.apply_to(slide);
        let live = self.with_live_texts(classed.as_ref().unwrap_or(slide));
        live.or(classed)
    }

    /// The presentation's slides as they show now.
    pub(crate) fn shown_slides(&self) -> Arc<[Slide]> {
        self.presentation
            .slides()
            .map(|slide| self.shown_slide(slide).unwrap_or_else(|| slide.clone()))
            .collect()
    }

    /// A class, a timer or the time of day changed. Only the slides it
    /// changed are drawn again (a timer changes every second, and the
    /// others mustn't redraw for it); an output showing one cuts to its new
    /// look once drawn, as for a screen. Props and screens follow.
    pub(crate) fn shown_text_changed(&mut self) {
        let slides = self.shown_slides();
        let changed: Vec<usize> = (0..slides.len())
            .filter(|index| slides.get(*index) != self.slides.get(*index))
            .collect();
        if !changed.is_empty() {
            self.slides = slides;
            // A drawing of a changed slide already on its way is dropped
            // when it arrives (see `slide_finished`).
            self.textures
                .retain(|(_, index, _, _), _| !changed.contains(index));
            self.pending
                .retain(|(_, index, _, _)| !changed.contains(index));
            for output in &mut self.outputs {
                if let Some(Content::Slide { index, .. }) = output.showing
                    && changed.contains(&index)
                {
                    output.showing = None;
                }
            }
        }
        self.build_looks();
        self.update(Instant::now());
    }

    /// Wakes at the next second while a slide, screen or prop shows the
    /// time of day; otherwise nothing ticks (idle stays idle).
    pub(crate) fn watch_clock(&mut self) {
        let shown = self.presentation.slides().any(shows_clock)
            || self
                .sent_screens
                .iter()
                .any(|sent| shows_clock(&sent.screen.slide))
            || self
                .props
                .iter()
                .any(|prop| shows_clock(&prop.design.slide));
        if !shown {
            self.next_clock = None;
        } else if self.next_clock.is_none() {
            // On the clock's own second, so the time changes when it does.
            let into_second = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(Duration::ZERO, |since| {
                    Duration::from_nanos(u64::from(since.subsec_nanos()))
                });
            self.next_clock = Some(Instant::now() + (Duration::from_secs(1) - into_second));
        }
    }
}
