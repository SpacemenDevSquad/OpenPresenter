//! Text boxes that show a slide's text (ADR-0010), relative to the live
//! one, or the live song's details. Any text box can, on a slide, a prop or
//! a screen. (Timers and the time of day are filled in by the output
//! engine.)

use crate::elements::element::Element;
use crate::slides::slide::Slide;
use crate::text::text_box::TextSource;

impl Slide {
    /// Whether any of its text boxes shows a slide's text (ADR-0010), so
    /// what it looks like depends on which slide is live.
    pub fn has_text_sources(&self) -> bool {
        self.text_boxes().any(|text_box| {
            text_box
                .text_source
                .as_ref()
                .is_some_and(TextSource::follows_slides)
        })
    }

    /// This slide as it shows while slide `index` of `slides` is live: each
    /// text box showing a slide's text ([`TextSource::follows_slides`])
    /// shows it in its own style (empty if there is no such slide), and no
    /// longer has a source. A Song info box shows `song_info`, the live
    /// song's details ([`Presentation::song_info_at`](crate::Presentation::song_info_at)).
    /// `None` if it has no such boxes (it shows as it is).
    pub fn with_text_sources(
        &self,
        slides: &[Slide],
        index: usize,
        song_info: &str,
    ) -> Option<Slide> {
        if !self.has_text_sources() {
            return None;
        }
        let mut shown = self.clone();
        for element in &mut shown.elements {
            if let Element::Text(text_box) = element
                && text_box
                    .text_source
                    .as_ref()
                    .is_some_and(TextSource::follows_slides)
                && let Some(source) = text_box.text_source.take()
            {
                text_box.text = match source {
                    TextSource::SongInfo => song_info.to_string(),
                    _ => source_text(slides, index, &source),
                };
                text_box.spans.clear();
            }
        }
        Some(shown)
    }
}

/// All the text of the slide `source` names, relative to slide `index`.
/// Previous and next skip disabled slides, as the show does. Boxes that
/// show other text themselves are left out: they hold only a placeholder.
fn source_text(slides: &[Slide], index: usize, source: &TextSource) -> String {
    let enabled = |position: &usize| slides.get(*position).is_some_and(|slide| !slide.disabled);
    let found = match source {
        TextSource::CurrentSlide => Some(index),
        TextSource::PreviousSlide => (0..index).rev().find(enabled),
        TextSource::NextSlide => (index + 1..slides.len()).find(enabled),
        TextSource::Timer { .. } | TextSource::CurrentTime(_) | TextSource::SongInfo => None,
    };
    found
        .and_then(|position| slides.get(position))
        .map(|slide| {
            slide
                .text_boxes()
                .filter(|text_box| text_box.text_source.is_none())
                .map(|text_box| text_box.text.as_str())
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/unit/text/sources.rs"]
mod tests;
