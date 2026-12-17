//! Slides and what is on them.

use crate::proto::text::Text;
use crate::proto::{Color, Empty};

/// `rv.data.PresentationSlide`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PresentationSlide {
    #[prost(message, optional, tag = "1")]
    pub base_slide: Option<Slide>,
}

/// `rv.data.Slide`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Slide {
    #[prost(message, repeated, tag = "1")]
    pub elements: Vec<SlideElement>,
    #[prost(bool, tag = "4")]
    pub draws_background_color: bool,
    #[prost(message, optional, tag = "5")]
    pub background_color: Option<Color>,
    /// The slide's size in ProPresenter (usually 1920 × 1080).
    #[prost(message, optional, tag = "6")]
    pub size: Option<Size>,
}

/// `rv.data.Graphics.Rect`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Rect {
    #[prost(message, optional, tag = "1")]
    pub origin: Option<Point>,
    #[prost(message, optional, tag = "2")]
    pub size: Option<Size>,
}

/// `rv.data.Graphics.Point`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Point {
    #[prost(double, tag = "1")]
    pub x: f64,
    #[prost(double, tag = "2")]
    pub y: f64,
}

/// `rv.data.Graphics.Size`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Size {
    #[prost(double, tag = "1")]
    pub width: f64,
    #[prost(double, tag = "2")]
    pub height: f64,
}

/// `rv.data.Graphics.EdgeInsets`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct EdgeInsets {
    #[prost(double, tag = "1")]
    pub left: f64,
    #[prost(double, tag = "2")]
    pub right: f64,
    #[prost(double, tag = "3")]
    pub top: f64,
    #[prost(double, tag = "4")]
    pub bottom: f64,
}

/// `rv.data.Graphics.Fill`: a solid color, a gradient, or media (only
/// noticed, to report).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Fill {
    #[prost(message, optional, tag = "1")]
    pub color: Option<Color>,
    #[prost(message, optional, tag = "2")]
    pub gradient: Option<Gradient>,
    #[prost(message, optional, tag = "3")]
    pub media: Option<Empty>,
    #[prost(bool, tag = "4")]
    pub enable: bool,
}

/// `rv.data.Graphics.Gradient`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Gradient {
    /// 0 straight, 1 round, 2 around a point.
    #[prost(int32, tag = "1")]
    pub kind: i32,
    /// Degrees counterclockwise: 0 is left to right.
    #[prost(double, tag = "2")]
    pub angle: f64,
    #[prost(message, repeated, tag = "4")]
    pub stops: Vec<ColorStop>,
}

/// `rv.data.Graphics.Gradient.ColorStop`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct ColorStop {
    #[prost(message, optional, tag = "1")]
    pub color: Option<Color>,
    /// 0.0–1.0.
    #[prost(double, tag = "2")]
    pub position: f64,
}

/// `rv.data.Graphics.Stroke`: an outline.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Stroke {
    /// 0 solid, 1 square dashes, 2 short dashes, 3 long dashes.
    #[prost(int32, tag = "1")]
    pub style: i32,
    #[prost(double, tag = "2")]
    pub width: f64,
    #[prost(message, optional, tag = "3")]
    pub color: Option<Color>,
    #[prost(bool, tag = "5")]
    pub enable: bool,
}

/// `rv.data.Graphics.Shadow`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Shadow {
    /// Degrees counterclockwise: 0 falls to the right, 270 down.
    #[prost(double, tag = "2")]
    pub angle: f64,
    /// How far it falls.
    #[prost(double, tag = "3")]
    pub offset: f64,
    /// How far it is blurred.
    #[prost(double, tag = "4")]
    pub radius: f64,
    #[prost(message, optional, tag = "5")]
    pub color: Option<Color>,
    /// 0.0–1.0.
    #[prost(double, tag = "6")]
    pub opacity: f64,
    #[prost(bool, tag = "7")]
    pub enable: bool,
}

/// `rv.data.Slide.Element`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct SlideElement {
    #[prost(message, optional, tag = "1")]
    pub element: Option<GraphicsElement>,
}

/// `rv.data.Graphics.Element`: a box on a slide.
#[derive(Clone, PartialEq, prost::Message)]
pub struct GraphicsElement {
    #[prost(string, tag = "2")]
    pub name: String,
    /// Where it is, in slide units (see [`Slide::size`]).
    #[prost(message, optional, tag = "3")]
    pub bounds: Option<Rect>,
    /// Degrees.
    #[prost(double, tag = "4")]
    pub rotation: f64,
    /// 0.0–1.0.
    #[prost(double, tag = "5")]
    pub opacity: f64,
    /// Background.
    #[prost(message, optional, tag = "9")]
    pub fill: Option<Fill>,
    /// Outline.
    #[prost(message, optional, tag = "10")]
    pub stroke: Option<Stroke>,
    #[prost(message, optional, tag = "11")]
    pub shadow: Option<Shadow>,
    #[prost(message, optional, tag = "13")]
    pub text: Option<Text>,
    #[prost(bool, tag = "16")]
    pub hidden: bool,
}
