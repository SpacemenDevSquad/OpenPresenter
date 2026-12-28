//! Rectangles, ellipses and the other shapes, and outlines.

use crate::color::Color;
use crate::frame::{Frame, SlideSize};
use crate::gradient::Gradient;
use crate::tag::Tag;
use serde::{Deserialize, Serialize};

/// How a rectangle's outline is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StrokeStyle {
    /// A continuous line.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

/// A rectangle on a slide, optionally with rounded corners.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rectangle {
    /// Where the rectangle is.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Makes the fill a gradient; `None` for one color.
    pub gradient: Option<Gradient>,
    /// Outline width in slide pixels; 0 for no outline. The outline is
    /// drawn inside the frame.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels; 0 for square corners.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl Rectangle {
    /// A new rectangle in the middle of a slide of `size`: 40% x 30% of
    /// the slide, filled with the logo blue, no outline, square corners.
    pub fn new_on(size: SlideSize) -> Self {
        Self {
            tag: Tag::new(),
            frame: Frame::centered(size, size.width * 2 / 5, size.height * 3 / 10),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            gradient: None,
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
        }
    }
}

/// An ellipse on a slide: the editor's "Circle". New ones are perfect
/// circles; stretched, they become ovals filling their frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ellipse {
    /// The box the ellipse fills.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Makes the fill a gradient; `None` for one color.
    pub gradient: Option<Gradient>,
    /// Outline width in slide pixels; 0 for no outline. The outline is
    /// drawn inside the frame.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl Ellipse {
    /// A new circle in the middle of a slide of `size`, 30% of the slide's
    /// height across, filled with the logo blue, no outline.
    pub fn new_on(size: SlideSize) -> Self {
        let across = size.height * 3 / 10;
        Self {
            tag: Tag::new(),
            frame: Frame::centered(size, across, across),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            gradient: None,
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            class: String::new(),
            hidden: false,
        }
    }
}

/// What a [`Shape`] is (ADR-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    /// Pointing up, its base along the bottom of its frame.
    Triangle,
    /// Five points, one at the top.
    Star,
    /// A heart.
    Heart,
}

/// A triangle, star or heart on a slide (ADR-0005). It fills its
/// frame; stretched, it stretches. Like a circle, it has a fill and an
/// outline but no corners.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shape {
    /// Which shape it is.
    pub kind: ShapeKind,
    /// The box the shape fills.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Makes the fill a gradient; `None` for one color.
    pub gradient: Option<Gradient>,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl Shape {
    /// A new `kind` in the middle of a slide of `size`, 30% of the slide's
    /// height across, filled with the logo blue, no outline (as a new
    /// circle).
    pub fn new_on(size: SlideSize, kind: ShapeKind) -> Self {
        let across = size.height * 3 / 10;
        Self {
            tag: Tag::new(),
            kind,
            frame: Frame::centered(size, across, across),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            gradient: None,
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            class: String::new(),
            hidden: false,
        }
    }
}

/// The background and outline settings every element has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Outline {
    /// Fill (background) color.
    pub fill: Color,
    /// Makes the fill a gradient: only for shapes and text boxes.
    pub gradient: Option<Gradient>,
    /// Outline width in slide pixels; 0 for none.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels.
    pub corner_radius: u32,
}

impl Outline {
    /// Whether the background shows at all.
    pub fn has_fill(&self) -> bool {
        self.fill.alpha > 0 || self.gradient.is_some_and(|gradient| gradient.end.alpha > 0)
    }
}
