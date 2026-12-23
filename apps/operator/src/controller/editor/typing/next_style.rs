//! Italic, underline, strikethrough, raised and lowered chosen while only
//! a caret shows: they change nothing yet, only the text typed next there,
//! as in other apps (ADR-0006).

use crate::controller::Controller;
use model::{Element, TextSpan, TextStyle};

/// Settings waiting for the next typed text at byte `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NextStyle {
    /// Where the caret stood when they were chosen.
    pub(crate) at: usize,
    /// The settings chosen; `None` keeps what the text there has.
    pub(crate) span: TextSpan,
}

impl NextStyle {
    /// `style` with the waiting settings on top.
    pub(crate) fn over(&self, mut style: TextStyle) -> TextStyle {
        let span = &self.span;
        style.italic = span.italic.unwrap_or(style.italic);
        style.underline = span.underline.unwrap_or(style.underline);
        style.strikethrough = span.strikethrough.unwrap_or(style.strikethrough);
        style.raise = span.raise.unwrap_or(style.raise);
        style
    }

    /// Puts the waiting settings on a typed part's span.
    fn apply(&self, part: &mut TextSpan) {
        let span = &self.span;
        part.italic = span.italic.or(part.italic);
        part.underline = span.underline.or(part.underline);
        part.strikethrough = span.strikethrough.or(part.strikethrough);
        part.raise = span.raise.or(part.raise);
    }
}

impl Controller {
    /// Changes one of the five settings: while typing with only a caret,
    /// for the text typed next; otherwise like
    /// [`change_text`](Self::change_text), for the selected characters or
    /// the whole of every selected box.
    pub(crate) fn change_text_or_next(
        &mut self,
        whole: impl Fn(&mut model::TextBox),
        part: impl Fn(&mut TextSpan, &TextStyle),
    ) {
        let only_caret = self.editor.typing.is_some() && self.text_selection().is_none();
        let Some(style) = self
            .typed_box()
            .filter(|_| only_caret)
            .map(|text_box| text_box.style.clone())
        else {
            self.change_text(whole, part);
            return;
        };
        let at = self.editor.caret.0;
        let mut next = match self.editor.next_style.take() {
            Some(next) if next.at == at => next,
            _ => NextStyle {
                at,
                span: TextSpan::default(),
            },
        };
        part(&mut next.span, &style);
        self.editor.next_style = Some(next);
        self.show_editor_toolbar();
    }

    /// The typed box's text changed from `old`: text typed where the caret
    /// stood gets the waiting settings. Any edit uses them up.
    pub(crate) fn apply_next_style(&mut self, index: usize, old: &str) {
        let Some(next) = self.editor.next_style.take() else {
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index)
            && let Some(typed) = inserted(old, &text_box.text, next.at)
        {
            text_box.style_range(typed, |part, _| next.apply(part));
        }
    }

    /// The caret moved to (`cursor`, `anchor`): settings waiting somewhere
    /// else are dropped.
    pub(crate) fn keep_next_style_at(&mut self, cursor: usize, anchor: usize) {
        if self
            .editor
            .next_style
            .as_ref()
            .is_some_and(|next| (cursor, anchor) != (next.at, next.at))
        {
            self.editor.next_style = None;
        }
    }
}

/// The bytes of `new` that were typed at `at` in `old`, if nothing else
/// changed.
pub(crate) fn inserted(old: &str, new: &str, at: usize) -> Option<std::ops::Range<usize>> {
    let added = new
        .len()
        .checked_sub(old.len())
        .filter(|added| *added > 0)?;
    let end = at + added;
    let same = old.get(..at)? == new.get(..at)? && old.get(at..)? == new.get(end..)?;
    same.then_some(at..end)
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/editor/typing/next_style.rs"]
mod tests;
