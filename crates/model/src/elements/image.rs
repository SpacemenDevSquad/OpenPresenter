//! Pictures on a slide.

use crate::color::Color;
use crate::elements::crop::Crop;
use crate::elements::shapes::StrokeStyle;
use crate::frame::{Frame, SlideSize};
use crate::stored_media::ImageId;
use crate::tag::Tag;
use serde::{Deserialize, Serialize};

/// A picture on a slide (ADR-0009), stretched to its frame. It has a
/// background and outline like the other elements.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageBox {
    /// Where the picture is.
    pub frame: Frame,
    /// Which picture.
    pub image: ImageId,
    /// Background color behind see-through parts (fully transparent for
    /// none).
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels: rounds the picture's corners too.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// How much of each side is cut off (ADR-0006); none to start.
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl ImageBox {
    /// A picture of `width` x `height` pixels, centered on a slide of
    /// `size` and as large as fits in 60% of it, keeping its shape.
    pub fn new_on(size: SlideSize, image: ImageId, width: u32, height: u32) -> Self {
        let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let scale =
            (f64::from(size.width) * 0.6 / width).min(f64::from(size.height) * 0.6 / height);
        Self {
            tag: Tag::new(),
            frame: Frame::centered(
                size,
                ((width * scale).round() as u32).max(1),
                ((height * scale).round() as u32).max(1),
            ),
            image,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
            crop: Crop::NONE,
        }
    }

    /// A picture filling a whole slide of `size` (a PowerPoint slide,
    /// ADR-0008).
    pub fn filling(size: SlideSize, image: ImageId) -> Self {
        Self {
            tag: Tag::new(),
            frame: Frame {
                x: 0,
                y: 0,
                width: size.width,
                height: size.height,
                rotation: 0,
            },
            image,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
            crop: Crop::NONE,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/image.rs"]
mod tests;
