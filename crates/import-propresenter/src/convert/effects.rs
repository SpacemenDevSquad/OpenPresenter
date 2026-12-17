//! Gradients, and the shadow, outline and line spacing of text.

use crate::convert::Unsupported;
use crate::convert::element::color_of;
use crate::proto;
use model::{Color, Gradient, LetterOutline, TextShadow};

/// The line spacing OpenPresenter accepts, in percent.
const LINE_SPACING: std::ops::RangeInclusive<f64> = 30.0..=500.0;

/// How tall a line usually is, in font sizes.
const LINE_HEIGHT: f64 = 1.2;

/// ProPresenter's angles go counterclockwise, ours clockwise.
fn clockwise(angle: f64) -> i32 {
    model::normalized_rotation(-(angle.round() as i32))
}

/// A gradient as its first color and what makes that a gradient. One with
/// more than two colors keeps its first and last, and a round one becomes
/// straight; both are counted. `None` without any color.
pub(crate) fn gradient_of(
    gradient: &proto::slide::Gradient,
    opacity: f64,
    unsupported: &mut Unsupported,
) -> Option<(Color, Option<Gradient>)> {
    let mut stops: Vec<_> = gradient.stops.iter().collect();
    stops.sort_by(|a, b| a.position.total_cmp(&b.position));
    let color = |stop: &proto::slide::ColorStop| {
        stop.color
            .as_ref()
            .map_or_else(Color::transparent, |color| color_of(color, opacity))
    };
    let (first, last) = (color(stops.first()?), color(stops.last()?));
    if stops.len() > 2 || gradient.kind != 0 {
        unsupported.gradients += 1;
    }
    let end = (stops.len() > 1).then(|| Gradient {
        end: last,
        angle: clockwise(gradient.angle),
    });
    Some((first, end))
}

/// The shadow of a box's text.
pub(crate) fn text_shadow(shadow: Option<&proto::slide::Shadow>, opacity: f64) -> TextShadow {
    let Some(shadow) = shadow.filter(|shadow| shadow.enable) else {
        return TextShadow::default();
    };
    // An unset opacity reads as 0, like a box's.
    let own = if shadow.opacity > 0.0 {
        shadow.opacity.min(1.0)
    } else {
        1.0
    };
    TextShadow {
        on: true,
        color: shadow
            .color
            .as_ref()
            .map_or(Color::BLACK, |color| color_of(color, own * opacity)),
        gradient: None,
        blur: shadow.radius.clamp(0.0, 400.0).round() as u32,
        distance: shadow.offset.clamp(0.0, 1000.0).round() as u32,
        angle: clockwise(shadow.angle),
    }
}

/// The outline of a box's letters, `font_size` large. As everywhere on a
/// Mac, its width is in percent of the font size (negative when the letters
/// are filled too) and half of it lies inside the letter; ours is only the
/// half outside.
pub(crate) fn letter_outline(
    attributes: Option<&proto::text::Attributes>,
    font_size: u32,
    opacity: f64,
) -> LetterOutline {
    let Some(attributes) = attributes.filter(|attributes| attributes.stroke_width.abs() > 0.01)
    else {
        return LetterOutline::default();
    };
    let width = attributes.stroke_width.abs() / 100.0 * f64::from(font_size) / 2.0;
    LetterOutline {
        width: width.round().clamp(1.0, 200.0) as u32,
        color: attributes
            .stroke_color
            .as_ref()
            .map_or(Color::BLACK, |color| color_of(color, opacity)),
    }
}

/// The line spacing of a box in percent, from how many times as tall its
/// lines are and the pixels added between them.
pub(crate) fn line_spacing(paragraph: Option<&proto::text::Paragraph>, font_size: u32) -> u32 {
    let Some(paragraph) = paragraph else {
        return 100;
    };
    let times = if paragraph.line_height_multiple > 0.0 {
        paragraph.line_height_multiple
    } else {
        1.0
    };
    let added = paragraph.line_spacing / (f64::from(font_size.max(1)) * LINE_HEIGHT);
    ((times + added) * 100.0)
        .round()
        .clamp(*LINE_SPACING.start(), *LINE_SPACING.end()) as u32
}

#[cfg(test)]
#[path = "../../tests/unit/convert/effects.rs"]
mod tests;
