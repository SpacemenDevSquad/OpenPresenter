//! Text boxes, shapes and pictures.

use crate::convert::Unsupported;
use crate::convert::effects::{gradient_of, letter_outline, line_spacing, text_shadow};
use crate::convert::text_style::text_style;
use crate::rtf::document::Alignment;
use crate::{proto, rtf};
use model::{
    Color, Element, Frame, Rectangle, SlideSize, StrokeStyle, TextAlignment, TextBox, TextSpan,
    VerticalAlignment,
};

/// One ProPresenter element: a text box, a rectangle (a shape with a
/// background or outline), or nothing (hidden, or an empty shape).
pub(crate) fn convert_element(
    element: &proto::slide::GraphicsElement,
    source: SlideSize,
    unsupported: &mut Unsupported,
) -> Option<Element> {
    if element.hidden {
        return None;
    }
    // An unset opacity reads as 0; ProPresenter writes 1 for visible boxes.
    let opacity = if element.opacity > 0.0 {
        element.opacity.min(1.0)
    } else {
        1.0
    };
    if element.rotation.abs() > 0.01 {
        unsupported.rotation += 1;
    }
    if element.shadow.as_ref().is_some_and(|shadow| shadow.enable) {
        unsupported.shadows += 1;
    }
    let frame = frame_of(element.bounds.as_ref(), source);
    let (fill, gradient) = match &element.fill {
        Some(fill) if fill.enable => {
            if fill.media.is_some() {
                unsupported.pictures += 1;
            }
            let gradient = fill
                .gradient
                .as_ref()
                .and_then(|gradient| gradient_of(gradient, opacity, unsupported));
            gradient.unwrap_or_else(|| {
                let color = fill.color.as_ref();
                let color = color.map_or_else(Color::transparent, |color| color_of(color, opacity));
                (color, None)
            })
        }
        _ => (Color::transparent(), None),
    };
    let (stroke_width, stroke_style, stroke_color) = match &element.stroke {
        Some(stroke) if stroke.enable && stroke.width > 0.0 => (
            stroke.width.round().max(1.0) as u32,
            match stroke.style {
                0 => StrokeStyle::Solid,
                2 => StrokeStyle::Dotted,
                _ => StrokeStyle::Dashed,
            },
            stroke
                .color
                .as_ref()
                .map_or(Color::WHITE, |color| color_of(color, opacity)),
        ),
        _ => (0, StrokeStyle::Solid, Color::WHITE),
    };

    let Some(text) = &element.text else {
        let see_through = fill.alpha == 0 && gradient.is_none_or(|it| it.end.alpha == 0);
        if see_through && stroke_width == 0 {
            return None;
        }
        let mut rectangle = Rectangle::new_on(source);
        rectangle.frame = frame;
        rectangle.fill = fill;
        rectangle.gradient = gradient;
        rectangle.stroke_width = stroke_width;
        rectangle.stroke_style = stroke_style;
        rectangle.stroke_color = stroke_color;
        rectangle.corner_radius = 0;
        return Some(Element::Rectangle(rectangle));
    };

    let attributes = text.attributes.as_ref();
    let paragraph = attributes.and_then(|attributes| attributes.paragraph_style.as_ref());
    let capitalization = attributes.map_or(0, |attributes| attributes.capitalization);
    if capitalization >= 2 {
        unsupported.capitalization += 1;
    }

    let document = rtf::parse(&text.rtf_data);
    // The box's style is the style of most of its text; the rest become
    // styled parts.
    let base = document
        .runs
        .iter()
        .max_by_key(|run| run.end - run.start)
        .map(|run| run.style.clone())
        .unwrap_or_default();
    let mut style = text_style(&base, attributes, opacity, source);
    style.shadow = text_shadow(text.shadow.as_ref(), opacity);
    style.letter_outline = letter_outline(attributes, style.font_size, opacity);
    style.line_spacing = line_spacing(paragraph, style.font_size);
    style.all_caps = capitalization == 1 || base.caps;
    style.alignment = match document.alignment {
        Some(Alignment::Left) => TextAlignment::Left,
        Some(Alignment::Center) => TextAlignment::Center,
        Some(Alignment::Right) => TextAlignment::Right,
        Some(Alignment::Justify) => TextAlignment::Justify,
        None => match paragraph.map_or(0, |paragraph| paragraph.alignment) {
            1 => TextAlignment::Right,
            2 => TextAlignment::Center,
            3 => TextAlignment::Justify,
            _ => TextAlignment::Left,
        },
    };
    style.vertical_alignment = match text.vertical_alignment {
        0 => VerticalAlignment::Top,
        2 => VerticalAlignment::Bottom,
        _ => VerticalAlignment::Middle,
    };
    // "Scale font up" (and up and down) fills the box like Autosize; "scale
    // down" only shrinks text that doesn't fit, which ProPresenter's own
    // size already does for the text as it is.
    style.autosize = matches!(text.scale_behavior, 3 | 4);

    let mut spans: Vec<TextSpan> = Vec::new();
    for run in &document.runs {
        let run_style = text_style(&run.style, attributes, opacity, source);
        let span = TextSpan {
            start: run.start,
            end: run.end,
            font_family: (run_style.font_family != style.font_family)
                .then(|| run_style.font_family.clone()),
            font_size: (run_style.font_size != style.font_size).then_some(run_style.font_size),
            weight: (run_style.weight != style.weight).then_some(run_style.weight),
            italic: (run_style.italic != style.italic).then_some(run_style.italic),
            underline: (run_style.underline != style.underline).then_some(run_style.underline),
            strikethrough: (run_style.strikethrough != style.strikethrough)
                .then_some(run_style.strikethrough),
            raise: None,
            color: (run_style.color != style.color).then_some(run_style.color),
        };
        if span.is_plain() {
            continue;
        }
        match spans.last_mut() {
            Some(last)
                if last.end == span.start
                    && TextSpan {
                        start: 0,
                        end: 0,
                        ..last.clone()
                    } == TextSpan {
                        start: 0,
                        end: 0,
                        ..span.clone()
                    } =>
            {
                last.end = span.end;
            }
            _ => spans.push(span),
        }
    }

    let margins = text.margins.clone().unwrap_or_default();
    let frame = inset(frame, &margins);
    Some(Element::Text(TextBox {
        tag: model::Tag::new(),
        frame,
        text: document.text,
        style,
        fill,
        gradient,
        stroke_width,
        stroke_style,
        stroke_color,
        corner_radius: 0,
        spans,
        import_lines: None,
        text_source: None,
        class: String::new(),
        hidden: false,
    }))
}

/// A box's frame from ProPresenter's bounds; the whole slide without them.
fn frame_of(bounds: Option<&proto::slide::Rect>, source: SlideSize) -> Frame {
    let origin = bounds
        .and_then(|bounds| bounds.origin.clone())
        .unwrap_or_default();
    match bounds.and_then(|bounds| bounds.size.clone()) {
        Some(size) if size.width >= 1.0 && size.height >= 1.0 => Frame {
            x: origin.x.round() as i32,
            y: origin.y.round() as i32,
            width: size.width.round() as u32,
            height: size.height.round() as u32,
            rotation: 0,
        },
        _ => Frame {
            x: 0,
            y: 0,
            width: source.width,
            height: source.height,
            rotation: 0,
        },
    }
}

/// `frame` with the text margins taken off each side.
fn inset(frame: Frame, margins: &proto::slide::EdgeInsets) -> Frame {
    let left = margins.left.max(0.0).round() as u32;
    let right = margins.right.max(0.0).round() as u32;
    let top = margins.top.max(0.0).round() as u32;
    let bottom = margins.bottom.max(0.0).round() as u32;
    Frame {
        x: frame.x + left as i32,
        y: frame.y + top as i32,
        width: frame.width.saturating_sub(left + right).max(1),
        height: frame.height.saturating_sub(top + bottom).max(1),
        rotation: 0,
    }
}

/// A ProPresenter color at `opacity`.
pub(crate) fn color_of(color: &proto::Color, opacity: f64) -> Color {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let alpha = (f64::from(color.alpha).clamp(0.0, 1.0) * opacity * 255.0).round() as u8;
    Color::rgba(
        channel(color.red),
        channel(color.green),
        channel(color.blue),
        alpha,
    )
}
