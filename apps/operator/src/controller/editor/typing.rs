//! Typing on the styled text itself (ADR-0018).
//!
//! The editor's image shows the text box exactly as it will look, styled
//! parts and all. An invisible text field takes the keys, so every
//! keyboard, input method, copy, paste and the usual shortcuts work; it
//! reports the text and where its caret and selection are. The caret and
//! selection are drawn on the image from where the text was drawn
//! ([`slide_render::TextGeometry`]), and clicks, drags, Up/Down and line
//! starts and ends are worked out from it too, because the invisible
//! field's own lines don't match the drawn ones.

use super::super::Controller;
use crate::{Editor, SelectionRect};
use model::{Element, TextBox};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::ops::Range;
use std::time::{Duration, Instant};

/// Presses closer together than this (in time, and in pixels of the
/// editor's image) count as a double or triple click.
const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);
const MULTI_CLICK_PIXELS: f32 = 6.0;

/// The last press on the text being typed.
#[derive(Debug, Clone)]
pub(in crate::controller) struct Press {
    at: Instant,
    x: f32,
    y: f32,
    /// 1, 2 or 3: a click, double-click or triple-click.
    clicks: u8,
    /// What the press selected (the caret, a word or a line); a drag keeps
    /// it selected.
    origin: Range<usize>,
    /// The mouse was dragged after the press (so it doesn't count toward
    /// a double click).
    dragged: bool,
}

/// Keys the editor moves the caret for itself (the field's own lines
/// differ from the drawn ones).
const KEY_UP: i32 = 0;
const KEY_DOWN: i32 = 1;
const KEY_LINE_START: i32 = 2;
const KEY_LINE_END: i32 = 3;
/// ⌘A: all the text.
const KEY_ALL: i32 = 4;

/// Style shortcuts while typing: ⌘B, ⌘I, ⌘U.
const SHORTCUT_BOLD: i32 = 0;
const SHORTCUT_ITALIC: i32 = 1;
const SHORTCUT_UNDERLINE: i32 = 2;

impl Controller {
    /// The invisible field's caret (`cursor`) or selection (from `anchor`)
    /// moved, or its text changed.
    pub fn editor_caret_changed(&mut self, cursor: i32, anchor: i32) {
        let Some(text) = self.typed_box().map(|text_box| text_box.text.clone()) else {
            return;
        };
        let at = |offset: i32| char_floor(&text, usize::try_from(offset).unwrap_or(0));
        let caret = (at(cursor), at(anchor));
        if caret != self.editor.caret {
            self.editor.caret = caret;
            // Where the field's caret goes back to when it gets the keys
            // again (after the size field had them, for example).
            if let Some(ui) = self.ui.upgrade() {
                let editor = ui.global::<Editor>();
                editor.set_caret_request_cursor(i32::try_from(caret.0).unwrap_or(i32::MAX));
                editor.set_caret_request_anchor(i32::try_from(caret.1).unwrap_or(i32::MAX));
            }
            self.show_caret();
            self.show_editor_toolbar();
        }
    }

    /// Up, Down, the start or end of the drawn line, or all the text (`key`), extending
    /// the selection with Shift (`extend`).
    pub fn editor_caret_key(&mut self, key: i32, extend: bool) {
        let Some(text_length) = self.typed_box().map(|text_box| text_box.text.len()) else {
            return;
        };
        if key == KEY_ALL {
            self.set_caret(text_length, 0);
            return;
        }
        let (cursor, anchor) = self.editor.caret;
        let geometry = self.editor.geometry.as_ref();
        let target = match key {
            KEY_UP => geometry
                .and_then(|geometry| geometry.vertical(cursor, -1))
                .unwrap_or(0),
            KEY_DOWN => geometry
                .and_then(|geometry| geometry.vertical(cursor, 1))
                .unwrap_or(text_length),
            KEY_LINE_START => geometry
                .and_then(|geometry| geometry.line_ends(cursor))
                .map_or(0, |(start, _)| start),
            KEY_LINE_END => geometry
                .and_then(|geometry| geometry.line_ends(cursor))
                .map_or(text_length, |(_, end)| end),
            _ => return,
        };
        self.set_caret(target, if extend { anchor } else { target });
    }

    /// A press on the text being typed, at slide position (`x`, `y`): as
    /// in other apps, one click places the caret (with Shift, selects up
    /// to there), a double-click selects the word and a triple-click the
    /// line (the text between line breaks). Only clicks that weren't drags,
    /// close together in time and place, count as double or triple.
    pub fn editor_caret_press(&mut self, x: f32, y: f32, extend: bool) {
        let Some(offset) = self.hit_text(x, y) else {
            return;
        };
        let Some(text) = self.typed_box().map(|text_box| text_box.text.clone()) else {
            return;
        };
        let now = Instant::now();
        let near = self.multi_click_distance();
        let clicks = match &self.editor.last_press {
            Some(press)
                if !extend
                    && !press.dragged
                    && now.duration_since(press.at) <= MULTI_CLICK_TIME
                    && (x - press.x).abs() <= near
                    && (y - press.y).abs() <= near =>
            {
                (press.clicks % 3) + 1
            }
            _ => 1,
        };
        let origin = match clicks {
            2 => word_at(&text, offset),
            3 => line_at(&text, offset),
            _ if extend => self.editor.caret.1..self.editor.caret.1,
            _ => offset..offset,
        };
        match clicks {
            2 | 3 => self.set_caret(origin.end, origin.start),
            _ => self.set_caret(offset, origin.start),
        }
        self.editor.last_press = Some(Press {
            at: now,
            x,
            y,
            clicks,
            origin,
            dragged: false,
        });
    }

    /// Dragging over the text being typed (the mouse has moved a few
    /// pixels since the press): selects from the press to (`x`, `y`), by
    /// whole words after a double-click and whole lines after a
    /// triple-click, always keeping what the press selected.
    pub fn editor_caret_drag(&mut self, x: f32, y: f32) {
        let Some(offset) = self.hit_text(x, y) else {
            return;
        };
        let Some(text) = self.typed_box().map(|text_box| text_box.text.clone()) else {
            return;
        };
        let Some(press) = &mut self.editor.last_press else {
            return;
        };
        press.dragged = true;
        let origin = press.origin.clone();
        let unit = match press.clicks {
            2 => word_at(&text, offset),
            3 => line_at(&text, offset),
            _ => offset..offset,
        };
        if offset < origin.start {
            self.set_caret(unit.start, origin.end);
        } else {
            self.set_caret(unit.end.max(origin.end), origin.start);
        }
    }

    /// How close (slide pixels) presses must be to count as one double or
    /// triple click: a few pixels on screen.
    fn multi_click_distance(&self) -> f32 {
        let slide_width = self.editor_slide_size().width.max(1) as f32;
        let canvas_width = self.editor.canvas.0.max(1) as f32;
        MULTI_CLICK_PIXELS * slide_width / canvas_width
    }

    /// ⌘B, ⌘I or ⌘U while typing: toggles bold, italic or underline for
    /// the selected text, or the whole box when nothing is selected.
    pub fn editor_style_shortcut(&mut self, shortcut: i32) {
        let Some(text_box) = self.typed_box() else {
            return;
        };
        let style = match self.text_selection() {
            Some((_, range)) => text_box.style_at(range.start),
            None => text_box.style.clone(),
        };
        match shortcut {
            SHORTCUT_BOLD => self.editor_set_weight(if style.weight >= 600 { 400 } else { 700 }),
            SHORTCUT_ITALIC => self.editor_set_italic(!style.italic),
            SHORTCUT_UNDERLINE => self.editor_set_underline(!style.underline),
            _ => {}
        }
    }

    /// The text box being typed into.
    pub(in crate::controller) fn typed_box(&self) -> Option<&TextBox> {
        match self.editor_slide()?.elements.get(self.editor.typing?)? {
            Element::Text(text_box) => Some(text_box),
            Element::Rectangle(_)
            | Element::Image(_)
            | Element::Ellipse(_)
            | Element::Shape(_)
            | Element::Video(_)
            | Element::LiveVideo(_)
            | Element::Audio(_) => None,
        }
    }

    /// While typing with text selected: the box and the selected bytes.
    pub(in crate::controller) fn text_selection(&self) -> Option<(usize, Range<usize>)> {
        let index = self.editor.typing?;
        let (cursor, anchor) = self.editor.caret;
        (cursor != anchor).then(|| (index, cursor.min(anchor)..cursor.max(anchor)))
    }

    /// Draws the caret and the selection where the text was drawn.
    pub(in crate::controller) fn show_caret(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let (cursor, anchor) = self.editor.caret;
        let geometry = self
            .editor
            .geometry
            .as_ref()
            .filter(|_| self.editor.typing.is_some());
        match geometry.and_then(|geometry| geometry.caret(cursor)) {
            Some((x, top, height)) => {
                editor.set_caret_x(x);
                editor.set_caret_y(top);
                editor.set_caret_height(height);
                editor.set_caret_shown(true);
            }
            None => editor.set_caret_shown(false),
        }
        let rects: Vec<SelectionRect> = geometry
            .map(|geometry| geometry.selection(cursor, anchor))
            .unwrap_or_default()
            .into_iter()
            .map(|(x, y, width, height)| SelectionRect {
                x,
                y,
                width,
                height,
            })
            .collect();
        editor.set_selection_rects(ModelRc::new(VecModel::from(rects)));
    }

    /// Moves the caret (and the invisible field's caret) to `cursor`,
    /// selecting from `anchor`.
    pub(super) fn set_caret(&mut self, cursor: usize, anchor: usize) {
        self.editor.caret = (cursor, anchor);
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_caret_request_cursor(i32::try_from(cursor).unwrap_or(i32::MAX));
            editor.set_caret_request_anchor(i32::try_from(anchor).unwrap_or(i32::MAX));
            editor.set_caret_request(editor.get_caret_request().wrapping_add(1));
        }
        self.show_caret();
        self.show_editor_toolbar();
    }

    /// The byte offset of the text being typed at slide position (`x`, `y`).
    fn hit_text(&self, x: f32, y: f32) -> Option<usize> {
        self.editor.geometry.as_ref()?.hit(x, y)
    }
}

/// `offset` moved back to the start of the character it is in, and no
/// further than the end of `text`.
fn char_floor(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// The word around byte `offset` (letters, digits and apostrophes); just
/// `offset` when it isn't in or next to one.
fn word_at(text: &str, offset: usize) -> Range<usize> {
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let offset = char_floor(text, offset);
    let start = text[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(offset, |(index, _)| index);
    let end = text[offset..]
        .char_indices()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(offset, |(index, c)| offset + index + c.len_utf8());
    start..end
}

/// The line around byte `offset`: the text between the line breaks before
/// and after it.
fn line_at(text: &str, offset: usize) -> Range<usize> {
    let offset = char_floor(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |index| offset + index);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_selects_the_word() {
        let text = "Amazing grace, how sweet";
        assert_eq!(&text[word_at(text, 10)], "grace");
        assert_eq!(&text[word_at(text, 8)], "grace", "at its start");
        assert_eq!(&text[word_at(text, 13)], "grace", "at its end");
        assert_eq!(word_at(text, 14), 14..14, "a space between words");
        assert_eq!(&"it’s here"[word_at("it’s here", 1)], "it’s");
    }

    #[test]
    fn a_triple_click_selects_the_line() {
        let text = "Amazing grace\nhow sweet the sound\nThat saved";
        assert_eq!(&text[line_at(text, 20)], "how sweet the sound");
        assert_eq!(&text[line_at(text, 2)], "Amazing grace");
        assert_eq!(&text[line_at(text, text.len())], "That saved");
    }

    #[test]
    fn offsets_stay_on_characters() {
        assert_eq!(char_floor("Café", 4), 3);
        assert_eq!(char_floor("Café", 99), 5);
    }
}
