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

/// Presses closer together than this, in time and in points on screen (as
/// the mouse moves, not the pixels of a Retina screen), count as a double
/// or triple click. The same as Slint's own, which decides the double-click
/// that starts typing.
const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);
const MULTI_CLICK_POINTS: f32 = 10.0;

/// The last press on the text being typed.
#[derive(Debug, Clone)]
pub(in crate::controller) struct Press {
    at: Instant,
    x: f32,
    y: f32,
    /// 1, 2 or 3: a click, double-click or triple-click.
    clicks: u8,
    /// Shift was held: selects from where the caret was.
    extend: bool,
    /// What the press selected (the caret, a word or a line); a drag keeps
    /// it selected. `None` until the text has been drawn: typing has only
    /// just started, and where the letters are isn't known yet.
    origin: Option<Range<usize>>,
    /// The mouse left the press's spot, so it was a drag, not a click.
    dragged: bool,
    /// Where a drag got to while `origin` wasn't known yet.
    drag_to: Option<(f32, f32)>,
}

impl Press {
    fn new(at: Instant, x: f32, y: f32, clicks: u8, extend: bool) -> Self {
        Self {
            at,
            x,
            y,
            clicks,
            extend,
            origin: None,
            dragged: false,
            drag_to: None,
        }
    }

    /// Which click a new press at (`x`, `y`) is: 2 or 3 if it follows this
    /// one closely in time and place (`near`, in slide pixels), otherwise
    /// the first. A fourth quick click starts over.
    fn next_click(&self, at: Instant, x: f32, y: f32, near: f32) -> u8 {
        if !self.dragged
            && !self.extend
            && at.duration_since(self.at) <= MULTI_CLICK_TIME
            && self.is_near(x, y, near)
        {
            self.clicks % 3 + 1
        } else {
            1
        }
    }

    fn is_near(&self, x: f32, y: f32, near: f32) -> bool {
        (x - self.x).abs() <= near && (y - self.y).abs() <= near
    }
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
    pub(super) fn double_click_to_type(&mut self, x: f32, y: f32) {
        self.editor.last_press = Some(Press::new(Instant::now(), x, y, 2, false));
        self.select_pressed();
    }

    /// Selects what the last press chose, if the text has been drawn;
    /// otherwise [`editor_drawn`](Self::editor_drawn) calls this again.
    pub(super) fn select_pressed(&mut self) {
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
            | Element::LiveInput(_)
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
}

/// `points` on screen as pixels of a slide `slide_width` wide, drawn on a
/// canvas of `canvas_width` **physical** pixels (`scale` to a point).
fn slide_distance(points: f32, slide_width: u32, canvas_width: u32, scale: f32) -> f32 {
    points * scale * slide_width.max(1) as f32 / canvas_width.max(1) as f32
}

/// The selection (caret, and where it starts) of a drag from `origin` to
/// `unit`: everything from one to the other, both included.
fn dragged_selection(origin: &Range<usize>, unit: &Range<usize>) -> (usize, usize) {
    if unit.start < origin.start {
        (unit.start, origin.end)
    } else {
        (unit.end.max(origin.end), origin.start)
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

/// What a double-click on the character at byte `offset` selects: its word
/// (letters, digits, accents and apostrophes), or the spaces or the single
/// sign there. Nothing at a line break or the end of the text.
fn word_at(text: &str, offset: usize) -> Range<usize> {
    let offset = char_floor(text, offset);
    let Some(clicked) = text[offset..].chars().next().filter(|c| *c != '\n') else {
        return offset..offset;
    };
    let is_word = |c: char| {
        // Accents written as characters of their own belong to their letter.
        c.is_alphanumeric() || matches!(c, '\'' | '’' | '\u{300}'..='\u{36F}')
    };
    let is_space = |c: char| c.is_whitespace() && c != '\n';
    let same: &dyn Fn(char) -> bool = if is_word(clicked) {
        &is_word
    } else if is_space(clicked) {
        &is_space
    } else {
        return offset..offset + clicked.len_utf8();
    };
    let before = text[..offset].trim_end_matches(same).len();
    let after = text[offset..].trim_start_matches(same).len();
    before..text.len() - after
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

    /// What a double-click on the `nth` character selects.
    fn double_click(text: &str, nth: usize) -> &str {
        let offset = text
            .char_indices()
            .nth(nth)
            .map_or(text.len(), |(at, _)| at);
        &text[word_at(text, offset)]
    }

    #[test]
    fn a_double_click_selects_the_word() {
        let text = "Amazing grace,  how sweet";
        for letter in 8..13 {
            assert_eq!(double_click(text, letter), "grace", "letter {letter}");
        }
        assert_eq!(double_click(text, 13), ",", "a sign is selected alone");
        assert_eq!(double_click(text, 14), "  ", "spaces together");
        assert_eq!(double_click(text, 7), " ", "not the word after it");
        assert_eq!(double_click("it’s here", 2), "it’s");
        assert_eq!(double_click("Cafe\u{301} no\u{308}el", 1), "Cafe\u{301}");
        assert_eq!(double_click("one\ntwo", 3), "", "the line break");
        assert_eq!(double_click("one\ntwo", 4), "two");
        assert_eq!(double_click("one", 99), "", "past the end");
        assert_eq!(double_click("", 0), "");
    }

    #[test]
    fn clicks_count_up_when_close_in_time_and_place() {
        let start = Instant::now();
        let later = |milliseconds| start + Duration::from_millis(milliseconds);
        let first = Press::new(start, 100.0, 100.0, 1, false);
        assert_eq!(first.next_click(later(200), 100.0, 100.0, 10.0), 2);
        assert_eq!(
            first.next_click(later(200), 109.0, 92.0, 10.0),
            2,
            "moved a bit"
        );
        assert_eq!(
            first.next_click(later(200), 111.0, 100.0, 10.0),
            1,
            "elsewhere"
        );
        assert_eq!(
            first.next_click(later(600), 100.0, 100.0, 10.0),
            1,
            "too late"
        );

        let second = Press::new(start, 100.0, 100.0, 2, false);
        assert_eq!(second.next_click(later(200), 100.0, 100.0, 10.0), 3);
        let third = Press::new(start, 100.0, 100.0, 3, false);
        assert_eq!(
            third.next_click(later(200), 100.0, 100.0, 10.0),
            1,
            "starts over"
        );

        let mut dragged = first.clone();
        dragged.dragged = true;
        assert_eq!(
            dragged.next_click(later(200), 100.0, 100.0, 10.0),
            1,
            "was a drag"
        );
        let mut shifted = first;
        shifted.extend = true;
        assert_eq!(shifted.next_click(later(200), 100.0, 100.0, 10.0), 1);
    }

    /// The bug behind having to click again and again: on a Retina screen
    /// (two pixels to a point) the distance was half what was meant.
    #[test]
    fn the_click_distance_is_the_same_on_a_retina_screen() {
        let normal = slide_distance(10.0, 1920, 960, 1.0);
        let retina = slide_distance(10.0, 1920, 1920, 2.0);
        assert_eq!(normal, 20.0);
        assert_eq!(normal, retina);
    }

    #[test]
    fn dragging_keeps_what_the_press_selected() {
        // Pressed on "grace" (8..13) of "Amazing grace how sweet".
        let word = 8..13;
        assert_eq!(
            dragged_selection(&word, &(14..17)),
            (17, 8),
            "on to \"how\""
        );
        assert_eq!(
            dragged_selection(&word, &(0..7)),
            (0, 13),
            "back to \"Amazing\""
        );
        assert_eq!(
            dragged_selection(&word, &word),
            (13, 8),
            "on the word itself"
        );
        // From a caret, by letters.
        assert_eq!(dragged_selection(&(5..5), &(9..9)), (9, 5));
        assert_eq!(dragged_selection(&(5..5), &(2..2)), (2, 5));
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
