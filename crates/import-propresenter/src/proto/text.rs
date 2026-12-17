//! Text and how it looks.

use crate::proto::Color;
use crate::proto::slide::{EdgeInsets, Shadow};

/// `rv.data.Graphics.Text`: the text as an RTF document, and how it sits
/// in its box.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Text {
    /// The style typed text gets; the RTF holds what the text looks like.
    #[prost(message, optional, tag = "3")]
    pub attributes: Option<Attributes>,
    #[prost(message, optional, tag = "4")]
    pub shadow: Option<Shadow>,
    #[prost(bytes = "vec", tag = "5")]
    pub rtf_data: Vec<u8>,
    /// 0 top, 1 middle, 2 bottom.
    #[prost(int32, tag = "6")]
    pub vertical_alignment: i32,
    /// 0 none, 1 grow the box, 2 shrink the text to fit, 3 grow it to
    /// fill, 4 both.
    #[prost(int32, tag = "7")]
    pub scale_behavior: i32,
    #[prost(message, optional, tag = "8")]
    pub margins: Option<EdgeInsets>,
}

/// `rv.data.Graphics.Text.Attributes`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Attributes {
    #[prost(message, optional, tag = "1")]
    pub font: Option<Font>,
    /// 0 none, 1 all caps, 2 small caps, 3 title case, 4 start case.
    #[prost(int32, tag = "2")]
    pub capitalization: i32,
    #[prost(message, optional, tag = "3")]
    pub text_solid_fill: Option<Color>,
    #[prost(message, optional, tag = "6")]
    pub paragraph_style: Option<Paragraph>,
    /// An outline around the letters.
    #[prost(double, tag = "11")]
    pub stroke_width: f64,
    #[prost(message, optional, tag = "12")]
    pub stroke_color: Option<Color>,
}

/// `rv.data.Graphics.Text.Attributes.Font`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Font {
    /// PostScript name, e.g. "HelveticaNeue-Bold".
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(double, tag = "2")]
    pub size: f64,
    #[prost(bool, tag = "4")]
    pub italic: bool,
    #[prost(bool, tag = "8")]
    pub bold: bool,
    /// Family name, e.g. "Helvetica Neue".
    #[prost(string, tag = "9")]
    pub family: String,
    /// Face name, e.g. "Bold".
    #[prost(string, tag = "10")]
    pub face: String,
}

/// `rv.data.Graphics.Text.Attributes.Paragraph`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Paragraph {
    /// 0 left, 1 right, 2 center, 3 justified, 4 natural (left).
    #[prost(int32, tag = "1")]
    pub alignment: i32,
    #[prost(double, tag = "5")]
    pub line_height_multiple: f64,
    #[prost(double, tag = "8")]
    pub line_spacing: f64,
}
