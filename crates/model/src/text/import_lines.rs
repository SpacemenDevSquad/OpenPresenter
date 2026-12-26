//! Text boxes of a theme, filled with imported text.

use crate::color::Color;
use crate::defaults::DEFAULT_MARGIN_FRACTION;
use crate::elements::shapes::StrokeStyle;
use crate::frame::{Frame, SlideSize};
use crate::text::style::TextStyle;
use crate::text::text_box::TextBox;

impl TextBox {
    /// A box filling a slide of `size` inside a 5% margin, in the default
    /// style. Text imports make one per slide.
    pub fn filling(size: SlideSize, text: impl Into<String>) -> Self {
        let margin_x = (f64::from(size.width) * DEFAULT_MARGIN_FRACTION).round() as u32;
        let margin_y = (f64::from(size.height) * DEFAULT_MARGIN_FRACTION).round() as u32;
        Self {
            tag: crate::Tag::new(),
            frame: Frame {
                x: margin_x as i32,
                y: margin_y as i32,
                width: size.width.saturating_sub(2 * margin_x).max(1),
                height: size.height.saturating_sub(2 * margin_y).max(1),
                rotation: 0,
            },
            text: text.into(),
            style: TextStyle::default_for(size),
            fill: Color::transparent(),
            gradient: None,
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            spans: Vec::new(),
            import_lines: None,
            text_source: None,
            class: String::new(),
            hidden: false,
        }
    }

    /// What a theme's import box shows (ADR-0010): "Text" once per line it
    /// holds, so it can be styled and sized but not typed into.
    pub fn import_placeholder(lines: u32) -> String {
        vec!["Text"; lines.max(1) as usize].join("\n")
    }

    /// Makes this box a theme's import box holding `lines` lines (showing
    /// its placeholder), or with `None` an ordinary box again (keeping the
    /// placeholder text, which can then be edited).
    pub fn set_import_lines(&mut self, lines: Option<u32>) {
        self.import_lines = lines;
        if let Some(lines) = lines {
            self.text = Self::import_placeholder(lines);
            // The placeholder takes the box's own style.
            self.spans.clear();
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/import_lines.rs"]
mod tests;
