//! Typing on the styled text itself (ADR-0006).
//!
//! The editor's image shows the text box exactly as it will look, styled
//! parts and all. An invisible text field takes the keys, so every
//! keyboard, input method, copy, paste and the usual shortcuts work; it
//! reports the text and where its caret and selection are. The caret and
//! selection are drawn on the image from where the text was drawn
//! ([`slide_render::TextGeometry`]), and clicks, drags, Up/Down and line
//! starts and ends are worked out from it too, because the invisible
//! field's own lines don't match the drawn ones.

pub(crate) mod next_style;
pub(crate) mod presses;
pub(crate) mod words;

use super::super::Controller;
use crate::controller::editor::typing::presses::{MULTI_CLICK_POINTS, Press, slide_distance};
use crate::controller::editor::typing::words::{char_floor, dragged_selection, line_at, word_at};
use crate::ui::{Editor, SelectionRect};
use model::{Element, TextBox};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::ops::Range;
use std::time::Instant;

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
            self.keep_next_style_at(caret.0, caret.1);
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
    /// line (the text between line breaks).
    pub fn editor_caret_press(&mut self, x: f32, y: f32, extend: bool) {
        let now = Instant::now();
        let near = self.multi_click_distance();
        let clicks = match &self.editor.last_press {
            Some(press) if !extend => press.next_click(now, x, y, near),
            _ => 1,
        };
        self.editor.last_press = Some(Press::new(now, x, y, clicks, extend));
        self.select_pressed();
    }

    /// The double-click that started typing, at slide position (`x`, `y`):
    /// selects the word there once the text is drawn. A third click then
    /// selects the line.
    pub(crate) fn double_click_to_type(&mut self, x: f32, y: f32) {
        self.editor.last_press = Some(Press::new(Instant::now(), x, y, 2, false));
        self.select_pressed();
    }

    /// Selects what the last press chose, if the text has been drawn;
    /// otherwise [`editor_drawn`](Self::editor_drawn) calls this again.
    pub(crate) fn select_pressed(&mut self) {
        let Some(press) = self.editor.last_press.clone() else {
            return;
        };
        if press.origin.is_some() {
            return;
        }
        let Some(unit) = self.unit_at(press.x, press.y, press.clicks) else {
            return;
        };
        let origin = if press.extend {
            self.editor.caret.1..self.editor.caret.1
        } else {
            unit.clone()
        };
        self.set_caret(unit.end, origin.start);
        if let Some(kept) = &mut self.editor.last_press {
            kept.origin = Some(origin);
        }
        if let Some((x, y)) = press.drag_to {
            self.editor_caret_drag(x, y);
        }
    }

    /// Dragging over the text being typed (the mouse has moved a few
    /// points since the press): selects from the press to (`x`, `y`), by
    /// whole words after a double-click and whole lines after a
    /// triple-click, always keeping what the press selected.
    pub fn editor_caret_drag(&mut self, x: f32, y: f32) {
        let near = self.multi_click_distance();
        let Some(press) = &mut self.editor.last_press else {
            return;
        };
        if !press.dragged && press.is_near(x, y, near) {
            // Still on the spot: a hand's wobble. It doesn't stop the next
            // press from being a double-click, and doesn't change the word
            // or line a double- or triple-click selected.
            if press.clicks > 1 {
                return;
            }
        } else {
            press.dragged = true;
        }
        let clicks = press.clicks;
        let Some(origin) = press.origin.clone() else {
            press.drag_to = Some((x, y));
            return;
        };
        let Some(unit) = self.unit_at(x, y, clicks) else {
            return;
        };
        let (cursor, anchor) = dragged_selection(&origin, &unit);
        self.set_caret(cursor, anchor);
    }

    /// What click number `clicks` chooses at slide position (`x`, `y`): the
    /// place between two letters (1), the word (2) or the line (3). `None`
    /// while the text hasn't been drawn.
    fn unit_at(&self, x: f32, y: f32, clicks: u8) -> Option<Range<usize>> {
        let geometry = self.editor.geometry.as_ref()?;
        let text = &self.typed_box()?.text;
        Some(match clicks {
            2 => word_at(text, geometry.character_at(x, y)?),
            3 => line_at(text, geometry.character_at(x, y)?),
            _ => {
                let offset = char_floor(text, geometry.hit(x, y)?);
                offset..offset
            }
        })
    }

    /// How close (slide pixels) presses must be to count as one double or
    /// triple click: a few points on screen.
    fn multi_click_distance(&self) -> f32 {
        let scale = self
            .ui
            .upgrade()
            .map_or(1.0, |ui| ui.window().scale_factor());
        slide_distance(
            MULTI_CLICK_POINTS,
            self.editor_slide_size().width,
            self.editor.canvas.0,
            scale,
        )
    }

    /// ⌘B, ⌘I or ⌘U while typing: toggles bold, italic or underline for
    /// the selected text, or the whole box when nothing is selected.
    pub fn editor_style_shortcut(&mut self, shortcut: i32) {
        let Some(text_box) = self.typed_box() else {
            return;
        };
        let style = match self.text_selection() {
            Some((_, range)) => text_box.style_at(range.start),
            None => self.caret_style().unwrap_or_else(|| text_box.style.clone()),
        };
        match shortcut {
            SHORTCUT_BOLD => self.editor_set_weight(if style.weight >= 600 { 400 } else { 700 }),
            SHORTCUT_ITALIC => self.editor_set_italic(!style.italic),
            SHORTCUT_UNDERLINE => self.editor_set_underline(!style.underline),
            _ => {}
        }
    }

    /// While typing with only a caret: the look of the text typed next
    /// there, with any settings chosen for it.
    pub(crate) fn caret_style(&self) -> Option<model::TextStyle> {
        if self.text_selection().is_some() {
            return None;
        }
        let style = self.typed_box()?.style_at(self.editor.caret.0);
        Some(match &self.editor.next_style {
            Some(next) => next.over(style),
            None => style,
        })
    }

    /// The text box being typed into.
    pub(crate) fn typed_box(&self) -> Option<&TextBox> {
        match self.editor_slide()?.elements.get(self.editor.typing?)? {
            Element::Text(text_box) => Some(text_box),
            Element::Rectangle(_)
            | Element::Image(_)
            | Element::Ellipse(_)
            | Element::Shape(_)
            | Element::Line(_)
            | Element::Video(_)
            | Element::LiveInput(_)
            | Element::Audio(_) => None,
        }
    }

    /// While typing with text selected: the box and the selected bytes.
    pub(crate) fn text_selection(&self) -> Option<(usize, Range<usize>)> {
        let index = self.editor.typing?;
        let (cursor, anchor) = self.editor.caret;
        (cursor != anchor).then(|| (index, cursor.min(anchor)..cursor.max(anchor)))
    }

    /// Draws the caret and the selection where the text was drawn.
    pub(crate) fn show_caret(&self) {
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
    pub(crate) fn set_caret(&mut self, cursor: usize, anchor: usize) {
        self.editor.caret = (cursor, anchor);
        self.keep_next_style_at(cursor, anchor);
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_caret_request_cursor(i32::try_from(cursor).unwrap_or(i32::MAX));
            editor.set_caret_request_anchor(i32::try_from(anchor).unwrap_or(i32::MAX));
            editor.set_caret_request(editor.get_caret_request().wrapping_add(1));
        }
        self.show_caret();
        self.show_editor_toolbar();
    }
}
