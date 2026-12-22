//! What macros change by class (ADR-0014), on the live presentation's
//! slides, on props and on screens.

use crate::app::content::image::Content;
use crate::app::running::Running;
use model::Slide;
use std::sync::Arc;
use std::time::Instant;

impl Running {
    /// The presentation's slides as they show: with what macros changed
    /// by class.
    pub(crate) fn shown_slides(&self) -> Arc<[Slide]> {
        let slides: Vec<Slide> = self.presentation.slides().cloned().collect();
        Arc::from(self.class_changes.apply_to_all(&slides))
    }

    /// A macro changed elements by class. Only the slides it changed are
    /// drawn again (a timer's text changes every second, and the others
    /// mustn't redraw for it); an output showing one cuts to its new look
    /// once drawn, as for a screen. Props and screens follow.
    pub(crate) fn classes_changed(&mut self) {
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
}
