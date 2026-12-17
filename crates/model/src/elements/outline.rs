//! The outline of any element.

use crate::color::Color;
use crate::elements::element::Element;
use crate::elements::shapes::{Outline, StrokeStyle};

impl Element {
    /// The element's background and outline.
    pub fn outline(&self) -> Outline {
        match self {
            Self::Text(text_box) => Outline {
                fill: text_box.fill,
                gradient: text_box.gradient,
                stroke_width: text_box.stroke_width,
                stroke_style: text_box.stroke_style,
                stroke_color: text_box.stroke_color,
                corner_radius: text_box.corner_radius,
            },
            Self::Rectangle(rectangle) => Outline {
                fill: rectangle.fill,
                gradient: rectangle.gradient,
                stroke_width: rectangle.stroke_width,
                stroke_style: rectangle.stroke_style,
                stroke_color: rectangle.stroke_color,
                corner_radius: rectangle.corner_radius,
            },
            Self::Image(image) => Outline {
                fill: image.fill,
                gradient: None,
                stroke_width: image.stroke_width,
                stroke_style: image.stroke_style,
                stroke_color: image.stroke_color,
                corner_radius: image.corner_radius,
            },
            // A sound has no background or outline: only its icon shows,
            // and only in the operator.
            Self::Audio(_) => Outline {
                fill: Color::transparent(),
                gradient: None,
                stroke_width: 0,
                stroke_style: StrokeStyle::Solid,
                stroke_color: Color::WHITE,
                corner_radius: 0,
            },
            Self::Video(video) => Outline {
                fill: video.fill,
                gradient: None,
                stroke_width: video.stroke_width,
                stroke_style: video.stroke_style,
                stroke_color: video.stroke_color,
                corner_radius: video.corner_radius,
            },
            Self::LiveInput(live) => Outline {
                fill: live.fill,
                gradient: None,
                stroke_width: live.stroke_width,
                stroke_style: live.stroke_style,
                stroke_color: live.stroke_color,
                corner_radius: live.corner_radius,
            },
            Self::Ellipse(ellipse) => Outline {
                fill: ellipse.fill,
                gradient: ellipse.gradient,
                stroke_width: ellipse.stroke_width,
                stroke_style: ellipse.stroke_style,
                stroke_color: ellipse.stroke_color,
                corner_radius: 0,
            },
            // All line, nothing behind it.
            Self::Line(line) => Outline {
                fill: Color::transparent(),
                gradient: None,
                stroke_width: line.stroke_width,
                stroke_style: line.stroke_style,
                stroke_color: line.stroke_color,
                corner_radius: 0,
            },
            Self::Shape(shape) => Outline {
                fill: shape.fill,
                gradient: shape.gradient,
                stroke_width: shape.stroke_width,
                stroke_style: shape.stroke_style,
                stroke_color: shape.stroke_color,
                corner_radius: 0,
            },
        }
    }

    /// Whether its background can be a gradient (ADR-0005): shapes and
    /// text boxes.
    pub fn can_have_gradient(&self) -> bool {
        matches!(
            self,
            Self::Text(_) | Self::Rectangle(_) | Self::Ellipse(_) | Self::Shape(_)
        )
    }

    /// Changes the element's background and outline. A gradient is left
    /// out where [`Self::can_have_gradient`] says no.
    pub fn set_outline(&mut self, outline: Outline) {
        let Outline {
            fill,
            gradient,
            stroke_width,
            stroke_style,
            stroke_color,
            corner_radius,
        } = outline;
        match self {
            Self::Text(text_box) => {
                text_box.fill = fill;
                text_box.gradient = gradient;
                text_box.stroke_width = stroke_width;
                text_box.stroke_style = stroke_style;
                text_box.stroke_color = stroke_color;
                text_box.corner_radius = corner_radius;
            }
            Self::Rectangle(rectangle) => {
                rectangle.fill = fill;
                rectangle.gradient = gradient;
                rectangle.stroke_width = stroke_width;
                rectangle.stroke_style = stroke_style;
                rectangle.stroke_color = stroke_color;
                rectangle.corner_radius = corner_radius;
            }
            Self::Image(image) => {
                image.fill = fill;
                image.stroke_width = stroke_width;
                image.stroke_style = stroke_style;
                image.stroke_color = stroke_color;
                image.corner_radius = corner_radius;
            }
            Self::Video(video) => {
                video.fill = fill;
                video.stroke_width = stroke_width;
                video.stroke_style = stroke_style;
                video.stroke_color = stroke_color;
                video.corner_radius = corner_radius;
            }
            Self::LiveInput(live) => {
                live.fill = fill;
                live.stroke_width = stroke_width;
                live.stroke_style = stroke_style;
                live.stroke_color = stroke_color;
                live.corner_radius = corner_radius;
            }
            Self::Audio(_) => {}
            Self::Line(line) => {
                line.stroke_width = stroke_width.max(1);
                line.stroke_style = stroke_style;
                line.stroke_color = stroke_color;
            }
            // An ellipse has no corners.
            Self::Ellipse(ellipse) => {
                ellipse.fill = fill;
                ellipse.gradient = gradient;
                ellipse.stroke_width = stroke_width;
                ellipse.stroke_style = stroke_style;
                ellipse.stroke_color = stroke_color;
            }
            // Nor does a triangle, star or heart.
            Self::Shape(shape) => {
                shape.fill = fill;
                shape.gradient = gradient;
                shape.stroke_width = stroke_width;
                shape.stroke_style = stroke_style;
                shape.stroke_color = stroke_color;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/outline.rs"]
mod tests;
