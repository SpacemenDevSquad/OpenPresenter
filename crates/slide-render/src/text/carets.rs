//! Where the caret and the selection are.

use crate::renderer::SlideRenderer;
use crate::text::drawing::justified_glyphs;
use model::{TextAlignment, TextBox};

impl SlideRenderer {
    /// Where a caret can stand in `text_box`'s text, as it is drawn, in
    /// slide pixels (ADR-0006). The slide editor draws its own caret and
    /// selection on the drawn slide with this, so typing looks exactly
    /// like the result.
    pub fn text_geometry(&mut self, text_box: &TextBox) -> TextGeometry {
        let (mut buffer, text_top) = self.lay_out_box(text_box, 1.0);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let frame = text_box.frame;
        let box_width = frame.width as f32;
        // The text as laid out (capitals may change byte lengths), and for
        // each of its character boundaries, the offset in the real text.
        let mut shown = String::new();
        let mut to_original: Vec<(usize, usize)> = Vec::new();
        for (original, c) in text_box.text.char_indices() {
            to_original.push((shown.len(), original));
            if text_box.style.all_caps {
                shown.extend(c.to_uppercase());
            } else {
                shown.push(c);
            }
        }
        to_original.push((shown.len(), text_box.text.len()));
        let original_of = |offset: usize| {
            let index = to_original.partition_point(|(shown_offset, _)| *shown_offset <= offset);
            to_original[index.saturating_sub(1)].1
        };
        let mut line_starts = vec![0];
        line_starts.extend(shown.match_indices('\n').map(|(index, _)| index + 1));

        let justify = text_box.style.alignment == TextAlignment::Justify;
        let mut lines = Vec::new();
        for run in buffer.layout_runs() {
            let base = line_starts.get(run.line_i).copied().unwrap_or(shown.len());
            let stretched = justify.then(|| justified_glyphs(&run, box_width)).flatten();
            let glyphs = stretched.as_deref().unwrap_or(run.glyphs);
            let mut carets: Vec<Caret> = glyphs
                .iter()
                .map(|glyph| Caret {
                    offset: original_of(base + glyph.start),
                    x: frame.x as f32 + glyph.x,
                })
                .collect();
            match glyphs.last() {
                Some(last) => carets.push(Caret {
                    offset: original_of(base + last.end),
                    x: frame.x as f32 + last.x + last.w,
                }),
                None => carets.push(Caret {
                    offset: original_of(base),
                    x: frame.x as f32
                        + match text_box.style.alignment {
                            TextAlignment::Center => box_width / 2.0,
                            TextAlignment::Right => box_width,
                            TextAlignment::Left | TextAlignment::Justify => 0.0,
                        },
                }),
            }
            lines.push(CaretLine {
                top: frame.y as f32 + text_top + run.line_top,
                height: run.line_height,
                carets,
            });
        }
        TextGeometry { lines }
    }
}

/// Where a caret can stand in a text box, line by line, in slide pixels
/// (see [`SlideRenderer::text_geometry`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextGeometry {
    /// The drawn lines, top to bottom (a wrapped line counts as several).
    pub lines: Vec<CaretLine>,
}

/// One drawn line of a text box.
#[derive(Debug, Clone, PartialEq)]
pub struct CaretLine {
    /// Top of the line.
    pub top: f32,
    /// Its height.
    pub height: f32,
    /// Caret positions along it, left to right.
    pub carets: Vec<Caret>,
}

/// A place a caret can stand: before the character at byte `offset` of the
/// text box's text, at `x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caret {
    /// Byte offset in [`TextBox::text`].
    pub offset: usize,
    /// Left–right position.
    pub x: f32,
}

impl TextGeometry {
    /// The line index and caret for byte `offset`: the first line with a
    /// caret there (else the nearest caret before it).
    pub(crate) fn find(&self, offset: usize) -> Option<(usize, Caret)> {
        let mut best: Option<(usize, Caret)> = None;
        for (line_index, line) in self.lines.iter().enumerate() {
            for caret in &line.carets {
                if caret.offset == offset {
                    return Some((line_index, *caret));
                }
                if caret.offset < offset
                    && best.is_none_or(|(_, found)| caret.offset >= found.offset)
                {
                    best = Some((line_index, *caret));
                }
            }
        }
        best.or_else(|| {
            let line = self.lines.first()?;
            Some((0, *line.carets.first()?))
        })
    }

    /// Where to draw the caret for byte `offset`: its left–right position,
    /// top and height.
    pub fn caret(&self, offset: usize) -> Option<(f32, f32, f32)> {
        let (line_index, caret) = self.find(offset)?;
        let line = &self.lines[line_index];
        Some((caret.x, line.top, line.height))
    }

    /// The byte offset nearest to the point (`x`, `y`): on the line at that
    /// height (the nearest line above or below it), at the nearest caret.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        nearest_caret(self.nearest_line(y)?, x).map(|caret| caret.offset)
    }

    /// The byte offset of the character drawn at the point (`x`, `y`), for
    /// clicks that choose a word or a line: on the line at that height, the
    /// character whose own width covers `x` (the first or last one beside
    /// the line). Unlike [`hit`](Self::hit), the right half of a letter is
    /// still that letter. An empty line gives the line's offset.
    pub fn character_at(&self, x: f32, y: f32) -> Option<usize> {
        let carets = &self.nearest_line(y)?.carets;
        // The last caret is after the last character.
        let characters = &carets[..carets.len().saturating_sub(1).max(1).min(carets.len())];
        characters
            .iter()
            .rev()
            .find(|caret| caret.x <= x)
            .or(characters.first())
            .map(|caret| caret.offset)
    }

    /// The line at height `y`, or the nearest above or below it.
    fn nearest_line(&self, y: f32) -> Option<&CaretLine> {
        self.lines
            .iter()
            .min_by(|a, b| distance_to_line(a, y).total_cmp(&distance_to_line(b, y)))
    }

    /// The offset `lines` lines below (negative: above) `offset`, at about
    /// the same left–right position. `None` past the first or last line.
    pub fn vertical(&self, offset: usize, lines: i32) -> Option<usize> {
        let (line_index, caret) = self.find(offset)?;
        let target = usize::try_from(line_index as i64 + i64::from(lines)).ok()?;
        nearest_caret(self.lines.get(target)?, caret.x).map(|caret| caret.offset)
    }

    /// The first and last offsets of the drawn line holding `offset`.
    pub fn line_ends(&self, offset: usize) -> Option<(usize, usize)> {
        let (line_index, _) = self.find(offset)?;
        let carets = &self.lines[line_index].carets;
        Some((carets.first()?.offset, carets.last()?.offset))
    }

    /// Rectangles (left, top, width, height) covering the text from byte
    /// `start` to `end`, one per drawn line it touches.
    pub fn selection(&self, start: usize, end: usize) -> Vec<(f32, f32, f32, f32)> {
        let (start, end) = (start.min(end), start.max(end));
        if start == end {
            return Vec::new();
        }
        self.lines
            .iter()
            .filter_map(|line| {
                let inside: Vec<&Caret> = line
                    .carets
                    .iter()
                    .filter(|caret| caret.offset >= start && caret.offset <= end)
                    .collect();
                let first = inside.first()?;
                let last = inside.last()?;
                let width = (last.x - first.x).max(0.0);
                // An empty line inside the selection still shows a sliver.
                let width = if width == 0.0 {
                    line.height / 4.0
                } else {
                    width
                };
                (inside.len() > 1 || (first.offset > start && first.offset < end)).then_some((
                    first.x,
                    line.top,
                    width,
                    line.height,
                ))
            })
            .collect()
    }
}

fn distance_to_line(line: &CaretLine, y: f32) -> f32 {
    if y < line.top {
        line.top - y
    } else if y > line.top + line.height {
        y - line.top - line.height
    } else {
        0.0
    }
}

fn nearest_caret(line: &CaretLine, x: f32) -> Option<&Caret> {
    line.carets
        .iter()
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
}

#[cfg(test)]
#[path = "../../tests/unit/text/carets.rs"]
mod tests;
