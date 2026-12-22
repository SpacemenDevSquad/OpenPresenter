//! Parts of a text box with their own look.

use crate::text::style::{TextSpan, TextStyle};
use crate::text::text_box::TextBox;

impl TextBox {
    /// Clears one setting from every span (the toolbar restyles the whole
    /// box), dropping spans that no longer change anything.
    pub fn clear_spans(&mut self, clear: impl Fn(&mut TextSpan)) {
        for span in &mut self.spans {
            clear(span);
        }
        self.spans.retain(|span| !span.is_plain());
    }

    /// Changes the style of the text in `range` (bytes) only, such as making
    /// one word bold (ADR-0006). `change` gets the part's span (empty where
    /// the text had none) and the box's style. Afterwards spans that repeat
    /// the box's style are tidied away and neighbors that look the same are
    /// joined. An end inside a character is moved to that character's
    /// start.
    pub fn style_range(
        &mut self,
        range: std::ops::Range<usize>,
        change: impl Fn(&mut TextSpan, &TextStyle),
    ) {
        let floor = |offset: usize| {
            let mut offset = offset.min(self.text.len());
            while !self.text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let (start, end) = (floor(range.start), floor(range.end));
        if start >= end {
            return;
        }
        // Every piece of the text with its own copy of its span, split at
        // the range's ends.
        let mut pieces: Vec<TextSpan> = Vec::new();
        for (piece, span) in self.pieces() {
            let mut cuts = vec![piece.start];
            cuts.extend(
                [start, end]
                    .into_iter()
                    .filter(|cut| piece.contains(cut) && *cut > piece.start),
            );
            cuts.push(piece.end);
            for window in cuts.windows(2) {
                let mut part = span.cloned().unwrap_or_default();
                part.start = window[0];
                part.end = window[1];
                if part.start < part.end {
                    pieces.push(part);
                }
            }
        }
        for part in &mut pieces {
            if part.start >= start && part.end <= end {
                change(part, &self.style);
            }
        }
        self.spans = tidy_spans(pieces, &self.style);
    }

    /// The style of the text at byte `offset`: the box's style with the
    /// span there (if any) on top. At the very end of the text, the style
    /// of its last character.
    pub fn style_at(&self, offset: usize) -> TextStyle {
        let span = self.spans.iter().find(|span| {
            (span.start..span.end).contains(&offset)
                || (offset == self.text.len() && span.end == offset && span.start < span.end)
        });
        self.resolved(span)
    }

    /// The styles used in `range` (bytes): one per differently styled
    /// piece of text it touches, so a toolbar can show "Multiple" where
    /// they differ. An empty range gives the style at its position.
    pub fn styles_in(&self, range: std::ops::Range<usize>) -> Vec<TextStyle> {
        if range.start >= range.end {
            return vec![self.style_at(range.start)];
        }
        let styles: Vec<TextStyle> = self
            .pieces()
            .into_iter()
            .filter(|(piece, _)| piece.start < range.end && piece.end > range.start)
            .map(|(_, span)| self.resolved(span))
            .collect();
        if styles.is_empty() {
            vec![self.style.clone()]
        } else {
            styles
        }
    }
}

/// Spans from consecutive parts of a text: settings equal to the box's
/// `style` are dropped, parts that change nothing are left out, and
/// neighbors that look the same are joined.
fn tidy_spans(parts: Vec<TextSpan>, style: &TextStyle) -> Vec<TextSpan> {
    let mut spans: Vec<TextSpan> = Vec::new();
    for mut part in parts {
        if part.font_family.as_deref() == Some(style.font_family.as_str()) {
            part.font_family = None;
        }
        if part.font_size == Some(style.font_size) {
            part.font_size = None;
        }
        if part.weight == Some(style.weight) {
            part.weight = None;
        }
        if part.italic == Some(style.italic) {
            part.italic = None;
        }
        if part.underline == Some(style.underline) {
            part.underline = None;
        }
        if part.strikethrough == Some(style.strikethrough) {
            part.strikethrough = None;
        }
        if part.raise == Some(style.raise) {
            part.raise = None;
        }
        if part.color == Some(style.color) {
            part.color = None;
        }
        if part.is_plain() {
            continue;
        }
        let same_look = |a: &TextSpan, b: &TextSpan| {
            TextSpan {
                start: 0,
                end: 0,
                ..a.clone()
            } == TextSpan {
                start: 0,
                end: 0,
                ..b.clone()
            }
        };
        match spans.last_mut() {
            Some(last) if last.end == part.start && same_look(last, &part) => last.end = part.end,
            _ => spans.push(part),
        }
    }
    spans
}

/// Length in bytes of the longest common start of `a` and `b`, on a
/// character boundary.
pub(crate) fn common_prefix(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.chars())
        .find(|((_, from_a), from_b)| from_a != from_b)
        .map_or_else(|| a.len().min(b.len()), |((index, _), _)| index)
}

/// Length in bytes of the longest common end of `a` and `b`, on a character
/// boundary.
pub(crate) fn common_suffix(a: &str, b: &str) -> usize {
    a.chars()
        .rev()
        .zip(b.chars().rev())
        .take_while(|(from_a, from_b)| from_a == from_b)
        .map(|(c, _)| c.len_utf8())
        .sum()
}

#[cfg(test)]
#[path = "../../tests/unit/text/spans.rs"]
mod tests;
