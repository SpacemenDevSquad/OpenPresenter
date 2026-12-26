//! Text boxes.

use crate::color::Color;
use crate::elements::shapes::StrokeStyle;
use crate::frame::Frame;
use crate::gradient::Gradient;
use crate::tag::Tag;
use crate::text::spans::{common_prefix, common_suffix};
use crate::text::style::{TextSpan, TextStyle};
use serde::{Deserialize, Serialize};

/// A box of text on a slide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextBox {
    /// Where the box is.
    pub frame: Frame,
    /// The text. May contain `\n` line breaks.
    pub text: String,
    /// How the text looks.
    pub style: TextStyle,
    /// Background color (fully transparent for none).
    pub fill: Color,
    /// Makes the background a gradient; `None` for one color.
    pub gradient: Option<Gradient>,
    /// Outline width in slide pixels; 0 for no outline. Drawn inside the
    /// frame.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius of the background and outline, in slide pixels.
    pub corner_radius: u32,
    /// Parts of the text styled differently from the box, in order
    /// (ADR-0005). Usually empty.
    pub spans: Vec<TextSpan>,
    /// On a theme (ADR-0010): this box receives the text of imported
    /// songs, this many lines per slide. `None` on every other box. At
    /// most one box of a theme has it.
    pub import_lines: Option<u32>,
    /// This box shows other text instead of its own (ADR-0010): a slide's
    /// (the live one, or the one before or after it), the live song's CCLI
    /// details, a timer, or the time of day.
    pub text_source: Option<TextSource>,
    /// The element's class name, for macros to find it (ADR-0010). Empty
    /// for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

/// What a text box shows instead of its own text (ADR-0010).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextSource {
    /// All the text of the live slide, from every text box, one after
    /// another.
    CurrentSlide,
    /// The same of the slide before the live one (disabled slides are
    /// skipped).
    PreviousSlide,
    /// The same of the slide after the live one (disabled slides are
    /// skipped).
    NextSlide,
    /// One of the library's timers, as the Show tab's Timers list shows it
    /// (ADR-0014).
    Timer {
        /// The timer's id in the library; `None` until one is chosen.
        timer: Option<i64>,
        /// The text's color once a timer that keeps counting is past
        /// zero; `None` keeps its color.
        overtime_color: Option<Color>,
    },
    /// The time of day.
    CurrentTime(Clock),
    /// The live slide's song details: author, copyright, CCLI song number
    /// and the church's CCLI license number, one to a line
    /// ([`DeckInfo::shown_lines`](crate::DeckInfo::shown_lines)).
    SongInfo,
}

/// How a text box shows the time of day (ADR-0010).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Clock {
    /// The time zone's name, such as "Europe/London"; `None` is the
    /// computer's.
    pub zone: Option<String>,
    /// "14:05" instead of "2:05 PM".
    pub twenty_four_hours: bool,
    /// With seconds: "2:05:09 PM".
    pub seconds: bool,
}

impl TextSource {
    /// Whether it shows a slide's text or its song's details, which
    /// depend on the live slide.
    pub fn follows_slides(&self) -> bool {
        matches!(
            self,
            Self::CurrentSlide | Self::PreviousSlide | Self::NextSlide | Self::SongInfo
        )
    }

    /// What the box shows in the editor, where there is no live slide,
    /// timer or clock.
    pub fn placeholder(&self) -> String {
        match self {
            Self::CurrentSlide => "Current slide".into(),
            Self::PreviousSlide => "Previous slide".into(),
            Self::NextSlide => "Next slide".into(),
            Self::Timer { .. } => "0:00".into(),
            Self::SongInfo => {
                "Author\n© Copyright\nCCLI Song # 1234567\nCCLI License # 1234567".into()
            }
            Self::CurrentTime(clock) => match (clock.twenty_four_hours, clock.seconds) {
                (false, false) => "12:00 PM",
                (false, true) => "12:00:00 PM",
                (true, false) => "12:00",
                (true, true) => "12:00:00",
            }
            .into(),
        }
    }
}

impl TextBox {
    /// The text split into consecutive pieces that cover all of it, each
    /// with the span that styles it (`None`: the box's style). Spans that
    /// are out of order, overlapping, empty, past the end of the text or
    /// not on character boundaries are skipped.
    pub fn pieces(&self) -> Vec<(std::ops::Range<usize>, Option<&TextSpan>)> {
        let text = &self.text;
        let mut pieces = Vec::new();
        let mut position = 0;
        for span in &self.spans {
            let valid = span.start >= position
                && span.start < span.end
                && span.end <= text.len()
                && text.is_char_boundary(span.start)
                && text.is_char_boundary(span.end);
            if !valid {
                continue;
            }
            if span.start > position {
                pieces.push((position..span.start, None));
            }
            pieces.push((span.start..span.end, Some(span)));
            position = span.end;
        }
        if position < text.len() || pieces.is_empty() {
            pieces.push((position..text.len(), None));
        }
        pieces
    }

    /// Replaces the text, moving the spans with it: text typed before or
    /// after a span shifts it, text typed inside it becomes part of it, and
    /// a span whose text was deleted is dropped.
    pub fn set_text(&mut self, text: String) {
        let old = &self.text;
        // The changed part: everything between the common start and end.
        let prefix = common_prefix(old, &text);
        let suffix = common_suffix(&old[prefix..], &text[prefix..]);
        let old_changed_end = old.len() - suffix;
        let new_changed_end = text.len() - suffix;
        let moved = |offset: usize, is_end: bool| {
            if offset < prefix || (offset == prefix && !is_end) {
                offset
            } else if offset >= old_changed_end {
                offset - old_changed_end + new_changed_end
            } else {
                // Inside the change: the end follows the typed text.
                if is_end { new_changed_end } else { prefix }
            }
        };
        for span in &mut self.spans {
            span.start = moved(span.start, false);
            span.end = moved(span.end, true);
        }
        self.spans.retain(|span| span.start < span.end);
        self.text = text;
    }

    /// Splits the box at byte `at` (Reflow's Insert Slide Break, ADR-0006):
    /// this box keeps the text before it and returns a copy with the text
    /// after it. Styled parts go with their text. `at` past the end (or not
    /// on a character boundary) is moved back to the nearest boundary.
    pub fn split_off(&mut self, at: usize) -> TextBox {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        let mut after = self.clone();
        after.text = self.text[at..].to_string();
        after.spans = self
            .spans
            .iter()
            .filter(|span| span.end > at)
            .map(|span| TextSpan {
                start: span.start.saturating_sub(at),
                end: span.end - at,
                ..span.clone()
            })
            .collect();
        self.text.truncate(at);
        self.spans.retain(|span| span.start < at);
        for span in &mut self.spans {
            span.end = span.end.min(at);
        }
        after
    }

    /// Adds `other`'s text (with its styled parts) after this box's, on a
    /// new line (Reflow joining two slides, ADR-0006). Nothing is added
    /// for an empty `other`; an empty box simply takes its text.
    pub fn append(&mut self, other: &TextBox) {
        if other.text.is_empty() {
            return;
        }
        let shift = if self.text.is_empty() {
            0
        } else {
            self.text.push('\n');
            self.text.len()
        };
        self.text.push_str(&other.text);
        self.spans.extend(other.spans.iter().map(|span| TextSpan {
            start: span.start + shift,
            end: span.end + shift,
            ..span.clone()
        }));
    }

    /// The box's style with `span`'s settings on top.
    pub(crate) fn resolved(&self, span: Option<&TextSpan>) -> TextStyle {
        let mut style = self.style.clone();
        if let Some(span) = span {
            if let Some(family) = &span.font_family {
                family.clone_into(&mut style.font_family);
            }
            style.font_size = span.font_size.unwrap_or(style.font_size);
            style.weight = span.weight.unwrap_or(style.weight);
            style.italic = span.italic.unwrap_or(style.italic);
            style.underline = span.underline.unwrap_or(style.underline);
            style.strikethrough = span.strikethrough.unwrap_or(style.strikethrough);
            style.raise = span.raise.unwrap_or(style.raise);
            style.color = span.color.unwrap_or(style.color);
        }
        style
    }

    /// The text as drawn: in capitals if the style says so.
    pub fn shown_text(&self) -> std::borrow::Cow<'_, str> {
        if self.style.all_caps {
            std::borrow::Cow::Owned(self.text.to_uppercase())
        } else {
            std::borrow::Cow::Borrowed(&self.text)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/text_box.rs"]
mod tests;
