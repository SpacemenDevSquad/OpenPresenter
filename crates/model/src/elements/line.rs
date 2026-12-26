//! A line on a slide: straight, or curved through points.

use crate::color::Color;
use crate::elements::curve;
use crate::elements::shapes::StrokeStyle;
use crate::frame::{Frame, SlideSize};
use crate::tag::Tag;
use serde::{Deserialize, Serialize};

/// A place a [`Line`] goes through, in slide pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinePoint {
    /// From the left.
    pub x: i32,
    /// From the top.
    pub y: i32,
}

/// A line (ADR-0005). It curves smoothly through its points, and is
/// straight with only two.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Line {
    /// The box around the points. Moving it moves the line. A line is
    /// never turned: its ends are moved instead.
    pub frame: Frame,
    /// The start, the points between and the end, from the frame's corner.
    points: Vec<LinePoint>,
    /// Width in slide pixels, at least 1.
    pub stroke_width: u32,
    /// Pattern.
    pub stroke_style: StrokeStyle,
    /// Color.
    pub stroke_color: Color,
    /// An arrowhead at the start.
    pub start_arrow: bool,
    /// An arrowhead at the end.
    pub end_arrow: bool,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere; the
    /// editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl Line {
    /// A new white line across the middle of a slide of `size`.
    pub fn new_on(size: SlideSize) -> Self {
        let frame = Frame::centered(size, size.width * 2 / 5, 1);
        let right = frame.width as i32;
        Self {
            tag: Tag::new(),
            frame,
            points: vec![LinePoint { x: 0, y: 0 }, LinePoint { x: right, y: 0 }],
            stroke_width: 8,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            start_arrow: false,
            end_arrow: false,
            class: String::new(),
            hidden: false,
        }
    }

    /// Its points on the slide, from the start to the end.
    pub fn points(&self) -> Vec<LinePoint> {
        self.points
            .iter()
            .map(|point| LinePoint {
                x: self.frame.x + point.x,
                y: self.frame.y + point.y,
            })
            .collect()
    }

    /// Makes it go through `points` on the slide. Nothing with fewer than
    /// two.
    pub fn set_points(&mut self, points: &[LinePoint]) {
        if points.len() < 2 {
            return;
        }
        let (mut left, mut top) = (points[0].x, points[0].y);
        let (mut right, mut bottom) = (left, top);
        for point in points {
            (left, top) = (left.min(point.x), top.min(point.y));
            (right, bottom) = (right.max(point.x), bottom.max(point.y));
        }
        self.frame = Frame {
            x: left,
            y: top,
            width: right.abs_diff(left).max(1),
            height: bottom.abs_diff(top).max(1),
            rotation: 0,
        };
        self.points = points
            .iter()
            .map(|point| LinePoint {
                x: point.x - left,
                y: point.y - top,
            })
            .collect();
    }

    /// Adds a point where the line is closest to `near` (on the slide), and
    /// returns its number.
    pub fn add_point(&mut self, near: LinePoint) -> usize {
        let near = (
            (near.x - self.frame.x) as f32,
            (near.y - self.frame.y) as f32,
        );
        let (segment, (x, y)) = curve::closest(&self.points, near);
        let number = (segment + 1).min(self.points.len());
        self.points.insert(
            number,
            LinePoint {
                x: x.round() as i32,
                y: y.round() as i32,
            },
        );
        self.set_points(&self.points());
        number
    }

    /// Takes out the points `numbers`, the ends too: the next point along
    /// is then the end. False, changing nothing, if fewer than the two
    /// points a line needs would be left.
    pub fn remove_points(&mut self, numbers: &[usize]) -> bool {
        let left: Vec<LinePoint> = self
            .points()
            .into_iter()
            .enumerate()
            .filter(|(number, _)| !numbers.contains(number))
            .map(|(_, point)| point)
            .collect();
        self.set_points(&left);
        left.len() >= 2
    }

    /// The line as short straight pieces, from the frame's corner: the ends
    /// of each, with `steps` pieces between two points. Just the two ends
    /// of a straight line.
    pub fn curve(&self, steps: usize) -> Vec<(f32, f32)> {
        curve::sampled(&self.points, steps)
    }

    /// How long an arrowhead is, in slide pixels. A short line has shorter
    /// ones.
    pub fn arrow_length(&self) -> f32 {
        let arrows = u8::from(self.start_arrow) + u8::from(self.end_arrow);
        if arrows == 0 {
            return 0.0;
        }
        let usual = self.stroke_width as f32 * 4.0 + 12.0;
        usual.min(curve::length(&self.curve(16)) / f32::from(arrows))
    }

    /// Half of how wide an arrowhead is at its base.
    pub fn arrow_half_width(&self) -> f32 {
        self.arrow_length() * 0.45
    }

    /// How far the line is drawn past its frame: half its width, the sides
    /// of its arrowheads, and where it curves out.
    pub(crate) fn overhang(&self) -> u32 {
        let (width, height) = (self.frame.width as f32, self.frame.height as f32);
        let past = self.curve(32).iter().fold(0.0_f32, |past, &(x, y)| {
            past.max(-x).max(-y).max(x - width).max(y - height)
        });
        let half = (self.stroke_width as f32 / 2.0).max(self.arrow_half_width());
        (past + half).ceil() as u32 + 1
    }

    /// Whether the line passes through the box `(left, top, right, bottom)`
    /// on the slide.
    pub fn touches(&self, (left, top, right, bottom): (i32, i32, i32, i32)) -> bool {
        let half = self.stroke_width as f32 / 2.0;
        let (left, top) = (
            (left - self.frame.x) as f32 - half,
            (top - self.frame.y) as f32 - half,
        );
        let (right, bottom) = (
            (right - self.frame.x) as f32 + half,
            (bottom - self.frame.y) as f32 + half,
        );
        self.curve(32)
            .windows(2)
            .any(|piece| curve::piece_touches(piece[0], piece[1], (left, top, right, bottom)))
    }

    /// The line stretched by `scale_x` and `scale_y`, its width by `scale`.
    pub(crate) fn scaled(&self, scale_x: f64, scale_y: f64, scale: f64) -> Self {
        let by = |value: i32, scale: f64| (f64::from(value) * scale).round() as i32;
        let points: Vec<LinePoint> = self
            .points()
            .iter()
            .map(|point| LinePoint {
                x: by(point.x, scale_x),
                y: by(point.y, scale_y),
            })
            .collect();
        let mut line = self.clone();
        line.set_points(&points);
        line.stroke_width = ((f64::from(self.stroke_width) * scale).round() as u32).max(1);
        line
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/line.rs"]
mod tests;
