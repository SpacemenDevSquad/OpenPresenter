//! A ProPresenter slide as an OpenPresenter slide (ADR-0017): each text box
//! where it is and styled as it is (font, size, weight, italic, underline,
//! strikethrough, color, alignment, capitals, background and outline,
//! including parts of the text styled differently), shapes as rectangles,
//! and the slide's background color.
//!
//! The slide is built at ProPresenter's size and then scaled to the deck's
//! size (see [`deck_size`]). What OpenPresenter can't show yet is counted in
//! [`Unsupported`], so the import can say so.

use crate::proto;
use crate::rtf::{self, Alignment, RunStyle};
use model::{
    Color, Element, Frame, Rectangle, Slide, SlideSize, StrokeStyle, TextAlignment, TextBox,
    TextSpan, TextStyle, VerticalAlignment,
};

/// Styling found on a song's slides that isn't imported, counted per kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unsupported {
    pub shadows: usize,
    pub letter_outlines: usize,
    pub line_spacing: usize,
    pub rotation: usize,
    pub gradients: usize,
    pub capitalization: usize,
}

impl Unsupported {
    /// The kinds found, in plain words.
    pub(crate) fn kinds(&self) -> Vec<&'static str> {
        [
            (self.shadows, "shadows"),
            (self.letter_outlines, "outlines around letters"),
            (self.line_spacing, "line spacing"),
            (self.rotation, "rotated boxes (imported straight)"),
            (self.gradients, "gradient and picture backgrounds"),
            (self.capitalization, "small caps and title case"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(_, kind)| kind)
        .collect()
    }
}

/// ProPresenter's slide size for a song (from its first slide that has
/// one), else 1920 × 1080.
pub(crate) fn source_size(presentation: &proto::Presentation) -> SlideSize {
    presentation
        .cues
        .iter()
        .flat_map(|cue| &cue.actions)
        .filter_map(base_slide)
        .find_map(|slide| slide.size.as_ref())
        .and_then(slide_size_of)
        .unwrap_or(SlideSize::WIDESCREEN)
}

/// The deck size for slides made at `source`: the OpenPresenter preset
/// with the nearest shape (16:9, 16:10 or 4:3).
pub(crate) fn deck_size(source: SlideSize) -> SlideSize {
    let aspect = |size: SlideSize| f64::from(size.width) / f64::from(size.height.max(1));
    let wanted = aspect(source);
    SlideSize::PRESETS
        .iter()
        .map(|(_, size)| *size)
        .min_by(|a, b| {
            (aspect(*a) - wanted)
                .abs()
                .total_cmp(&(aspect(*b) - wanted).abs())
        })
        .unwrap_or(SlideSize::WIDESCREEN)
}

fn slide_size_of(size: &proto::Size) -> Option<SlideSize> {
    (size.width >= 1.0 && size.height >= 1.0).then(|| SlideSize {
        width: size.width.round() as u32,
        height: size.height.round() as u32,
    })
}

/// The slide shown by a cue's slide action, if it has one.
fn base_slide(action: &proto::Action) -> Option<&proto::Slide> {
    action
        .slide
        .as_ref()?
        .presentation
        .as_ref()?
        .base_slide
        .as_ref()
}

/// A cue as a slide made at `source` size and scaled to `deck`, and whether
/// the cue has media (pictures, video or audio, not imported).
pub(crate) fn convert_cue(
    cue: &proto::Cue,
    source: SlideSize,
    deck: SlideSize,
    unsupported: &mut Unsupported,
) -> (Slide, bool) {
    let mut elements = Vec::new();
    let mut has_media = false;
    for action in &cue.actions {
        has_media |= action.media.is_some();
        let Some(slide) = base_slide(action) else {
            continue;
        };
        if slide.draws_background_color
            && let Some(color) = &slide.background_color
        {
            let mut background = Rectangle::new_on(source);
            background.frame = Frame {
                x: 0,
                y: 0,
                width: source.width,
                height: source.height,
                rotation: 0,
            };
            background.fill = color_of(color, 1.0);
            background.stroke_width = 0;
            elements.push(Element::Rectangle(background));
        }
        for element in slide
            .elements
            .iter()
            .filter_map(|element| element.element.as_ref())
        {
            if let Some(converted) = convert_element(element, source, unsupported) {
                elements.push(converted);
            }
        }
    }
    let has_text = elements.iter().any(
        |element| matches!(element, Element::Text(text_box) if !text_box.text.trim().is_empty()),
    );
    let slide = if elements.is_empty() || (!has_text && has_media) {
        // Nothing to show (or only media): a blank slide to type on, so the
        // song keeps its order.
        Slide::blank(deck)
    } else {
        Slide {
            elements,
            ..Slide::default()
        }
        .scaled(source, deck)
    };
    (slide, has_media)
}

/// One ProPresenter element: a text box, a rectangle (a shape with a
/// background or outline), or nothing (hidden, or an empty shape).
fn convert_element(
    element: &proto::GraphicsElement,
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
    let fill = match &element.fill {
        Some(fill) if fill.enable => {
            if fill.gradient.is_some() || fill.media.is_some() {
                unsupported.gradients += 1;
            }
            fill.color
                .as_ref()
                .map_or_else(Color::transparent, |color| color_of(color, opacity))
        }
        _ => Color::transparent(),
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
        if fill.alpha == 0 && stroke_width == 0 {
            return None;
        }
        let mut rectangle = Rectangle::new_on(source);
        rectangle.frame = frame;
        rectangle.fill = fill;
        rectangle.stroke_width = stroke_width;
        rectangle.stroke_style = stroke_style;
        rectangle.stroke_color = stroke_color;
        rectangle.corner_radius = 0;
        return Some(Element::Rectangle(rectangle));
    };

    if text.shadow.as_ref().is_some_and(|shadow| shadow.enable) {
        unsupported.shadows += 1;
    }
    let attributes = text.attributes.as_ref();
    if attributes.is_some_and(|attributes| attributes.stroke_width.abs() > 0.01) {
        unsupported.letter_outlines += 1;
    }
    let paragraph = attributes.and_then(|attributes| attributes.paragraph_style.as_ref());
    if paragraph.is_some_and(|paragraph| {
        (paragraph.line_height_multiple != 0.0
            && (paragraph.line_height_multiple - 1.0).abs() > 0.01)
            || paragraph.line_spacing.abs() > 0.01
    }) {
        unsupported.line_spacing += 1;
    }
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
        frame,
        text: document.text,
        style,
        fill,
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

/// The style of a run of text: what the RTF says, else the box's
/// attributes, else OpenPresenter's defaults.
fn text_style(
    run: &RunStyle,
    attributes: Option<&proto::Attributes>,
    opacity: f64,
    source: SlideSize,
) -> TextStyle {
    let mut style = TextStyle::default_for(source);
    let font = attributes.and_then(|attributes| attributes.font.as_ref());
    let (family, weight, italic) = font_of(run.font.as_deref(), font);
    if let Some(family) = family {
        style.font_family = family;
    }
    style.weight = if run.bold { weight.max(700) } else { weight };
    style.italic = italic || run.italic;
    if let Some(size) = run
        .size
        .or_else(|| font.map(|font| font.size).filter(|size| *size > 0.0))
    {
        style.font_size = (size.round() as u32).max(1);
    }
    style.underline = run.underline;
    style.strikethrough = run.strikethrough;
    let fill = attributes.and_then(|attributes| attributes.text_solid_fill.as_ref());
    style.color = match (run.color, fill) {
        (Some([red, green, blue]), fill) => {
            let alpha = fill.map_or(1.0, |fill| f64::from(fill.alpha).clamp(0.0, 1.0));
            Color::rgba(red, green, blue, ((alpha * opacity) * 255.0).round() as u8)
        }
        (None, Some(fill)) => color_of(fill, opacity),
        (None, None) => Color::WHITE,
    };
    style
}

/// The family, weight and italic of a font named `postscript_name` in the
/// RTF, using ProPresenter's own font record when it is the same font.
fn font_of(
    postscript_name: Option<&str>,
    font: Option<&proto::Font>,
) -> (Option<String>, u16, bool) {
    if let Some(font) = font.filter(|font| {
        !font.family.trim().is_empty()
            && postscript_name.is_none_or(|name| name.eq_ignore_ascii_case(&font.name))
    }) {
        let face = font.face.as_str();
        let weight = weight_of(face).max(if font.bold { 700 } else { 0 });
        let italic = font.italic || is_italic(face);
        return (Some(font.family.trim().to_string()), weight, italic);
    }
    let Some(name) = postscript_name.filter(|name| !name.trim().is_empty()) else {
        return (None, 400, false);
    };
    let (family, face) = name.split_once('-').unwrap_or((name, ""));
    (Some(family_of(family)), weight_of(face), is_italic(face))
}

/// A family name from the family part of a PostScript name:
/// "HelveticaNeue" → "Helvetica Neue", "TimesNewRomanPSMT" → "Times New
/// Roman", "ArialMT" → "Arial".
fn family_of(postscript_family: &str) -> String {
    let trimmed = postscript_family
        .strip_suffix("PSMT")
        .or_else(|| postscript_family.strip_suffix("MT"))
        .unwrap_or(postscript_family);
    let mut family = String::new();
    let mut previous: Option<char> = None;
    for c in trimmed.chars() {
        // A space before a capital that follows a small letter.
        if c.is_uppercase() && previous.is_some_and(char::is_lowercase) {
            family.push(' ');
        }
        family.push(c);
        previous = Some(c);
    }
    family
}

/// A font weight from a face name such as "Bold", "SemiboldItalic" or
/// "Light".
fn weight_of(face: &str) -> u16 {
    let face = face.to_lowercase().replace([' ', '-', '_'], "");
    // Longest names first, so "semibold" isn't read as "bold".
    const WEIGHTS: [(&str, u16); 16] = [
        ("extralight", 200),
        ("ultralight", 200),
        ("extrabold", 800),
        ("ultrabold", 800),
        ("semibold", 600),
        ("demibold", 600),
        ("hairline", 100),
        ("medium", 500),
        ("heavy", 800),
        ("black", 900),
        ("light", 300),
        ("thin", 100),
        ("bold", 700),
        ("book", 400),
        ("regular", 400),
        ("roman", 400),
    ];
    WEIGHTS
        .iter()
        .find(|(name, _)| face.contains(name))
        .map_or(400, |(_, weight)| *weight)
}

fn is_italic(face: &str) -> bool {
    let face = face.to_lowercase();
    face.contains("italic") || face.contains("oblique")
}

/// A box's frame from ProPresenter's bounds; the whole slide without them.
fn frame_of(bounds: Option<&proto::Rect>, source: SlideSize) -> Frame {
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
fn inset(frame: Frame, margins: &proto::EdgeInsets) -> Frame {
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
fn color_of(color: &proto::Color, opacity: f64) -> Color {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let alpha = (f64::from(color.alpha).clamp(0.0, 1.0) * opacity * 255.0).round() as u8;
    Color::rgba(
        channel(color.red),
        channel(color.green),
        channel(color.blue),
        alpha,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_names_come_from_postscript_names() {
        assert_eq!(family_of("HelveticaNeue"), "Helvetica Neue");
        assert_eq!(family_of("TimesNewRomanPSMT"), "Times New Roman");
        assert_eq!(family_of("ArialMT"), "Arial");
        assert_eq!(family_of("Montserrat"), "Montserrat");
        assert_eq!(
            font_of(Some("HelveticaNeue-BoldItalic"), None),
            (Some("Helvetica Neue".into()), 700, true)
        );
        assert_eq!(
            font_of(Some("Georgia"), None),
            (Some("Georgia".into()), 400, false)
        );
    }

    #[test]
    fn weights_come_from_face_names() {
        assert_eq!(weight_of("Bold"), 700);
        assert_eq!(weight_of("SemiboldItalic"), 600);
        assert_eq!(weight_of("Light"), 300);
        assert_eq!(weight_of("UltraLight"), 200);
        assert_eq!(weight_of(""), 400);
        assert_eq!(weight_of("Medium"), 500);
    }

    #[test]
    fn decks_get_the_preset_nearest_the_slide_shape() {
        let size = |width, height| SlideSize { width, height };
        assert_eq!(deck_size(size(1920, 1080)), SlideSize::WIDESCREEN);
        assert_eq!(deck_size(size(1280, 720)), SlideSize::WIDESCREEN);
        assert_eq!(deck_size(size(1024, 768)), SlideSize::STANDARD);
        assert_eq!(deck_size(size(1920, 1200)), SlideSize::WIDE);
    }
}
