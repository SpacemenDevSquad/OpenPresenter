//! Anything that can be on a slide.

use crate::elements::audio::AudioBox;
use crate::elements::crop::Crop;
use crate::elements::image::ImageBox;
use crate::elements::line::Line;
use crate::elements::live_input::{LiveInputBox, LiveKind};
use crate::elements::shapes::{Ellipse, Rectangle, Shape};
use crate::elements::video::VideoBox;
use crate::frame::Frame;
use crate::tag::Tag;
use crate::text::effects::{LetterOutline, TextShadow};
use crate::text::style::{TextSpan, TextStyle};
use crate::text::text_box::TextBox;
use serde::{Deserialize, Serialize};

/// Something on a slide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    /// A box of text.
    Text(TextBox),
    /// A rectangle.
    Rectangle(Rectangle),
    /// A picture (ADR-0009).
    Image(ImageBox),
    /// An ellipse (the editor's "Circle").
    Ellipse(Ellipse),
    /// A video (ADR-0011).
    Video(VideoBox),
    /// A sound (ADR-0012): plays while its slide is live; the operator
    /// shows it as a small icon, the output not at all.
    Audio(AudioBox),
    /// A triangle, star or heart (ADR-0005).
    Shape(Shape),
    /// A live input (ADR-0013): a camera, a sound input or a
    /// display.
    LiveInput(LiveInputBox),
    /// A line, straight or curved, with or without arrowheads (ADR-0005).
    Line(Line),
}

impl Element {
    /// Where the element is.
    pub fn frame(&self) -> &Frame {
        match self {
            Self::Text(text_box) => &text_box.frame,
            Self::Rectangle(rectangle) => &rectangle.frame,
            Self::Image(image) => &image.frame,
            Self::Video(video) => &video.frame,
            Self::Audio(audio) => &audio.frame,
            Self::Ellipse(ellipse) => &ellipse.frame,
            Self::Shape(shape) => &shape.frame,
            Self::LiveInput(live) => &live.frame,
            Self::Line(line) => &line.frame,
        }
    }

    /// Where the element is, to change it.
    pub fn frame_mut(&mut self) -> &mut Frame {
        match self {
            Self::Text(text_box) => &mut text_box.frame,
            Self::Rectangle(rectangle) => &mut rectangle.frame,
            Self::Image(image) => &mut image.frame,
            Self::Video(video) => &mut video.frame,
            Self::Audio(audio) => &mut audio.frame,
            Self::Ellipse(ellipse) => &mut ellipse.frame,
            Self::Shape(shape) => &mut shape.frame,
            Self::LiveInput(live) => &mut live.frame,
            Self::Line(line) => &mut line.frame,
        }
    }

    /// Its name while open (ADR-0024), to change it.
    pub fn tag_mut(&mut self) -> &mut Tag {
        match self {
            Self::Text(text_box) => &mut text_box.tag,
            Self::Rectangle(rectangle) => &mut rectangle.tag,
            Self::Image(image) => &mut image.tag,
            Self::Video(video) => &mut video.tag,
            Self::Audio(audio) => &mut audio.tag,
            Self::Ellipse(ellipse) => &mut ellipse.tag,
            Self::Shape(shape) => &mut shape.tag,
            Self::LiveInput(live) => &mut live.tag,
            Self::Line(line) => &mut line.tag,
        }
    }

    /// Its name while open (ADR-0024).
    pub fn tag(&self) -> Tag {
        match self {
            Self::Text(text_box) => text_box.tag,
            Self::Rectangle(rectangle) => rectangle.tag,
            Self::Image(image) => image.tag,
            Self::Video(video) => video.tag,
            Self::Audio(audio) => audio.tag,
            Self::Ellipse(ellipse) => ellipse.tag,
            Self::Shape(shape) => shape.tag,
            Self::LiveInput(live) => live.tag,
            Self::Line(line) => line.tag,
        }
    }

    /// The element stretched by `scale_x` and `scale_y`; sizes that aren't
    /// tied to a direction (font size, outline, corners) follow `scale`.
    pub(crate) fn scaled(&self, scale_x: f64, scale_y: f64, scale: f64) -> Self {
        let by = |value: u32| (f64::from(value) * scale).round() as u32;
        match self {
            Self::Text(text_box) => Self::Text(TextBox {
                frame: text_box.frame.scaled(scale_x, scale_y),
                style: TextStyle {
                    font_size: by(text_box.style.font_size).max(1),
                    letter_outline: LetterOutline {
                        width: by(text_box.style.letter_outline.width),
                        ..text_box.style.letter_outline
                    },
                    shadow: TextShadow {
                        blur: by(text_box.style.shadow.blur),
                        distance: by(text_box.style.shadow.distance),
                        ..text_box.style.shadow
                    },
                    ..text_box.style.clone()
                },
                stroke_width: by(text_box.stroke_width),
                corner_radius: by(text_box.corner_radius),
                spans: text_box
                    .spans
                    .iter()
                    .map(|span| TextSpan {
                        font_size: span.font_size.map(|size| by(size).max(1)),
                        ..span.clone()
                    })
                    .collect(),
                ..text_box.clone()
            }),
            Self::Rectangle(rectangle) => Self::Rectangle(Rectangle {
                frame: rectangle.frame.scaled(scale_x, scale_y),
                stroke_width: by(rectangle.stroke_width),
                corner_radius: by(rectangle.corner_radius),
                ..rectangle.clone()
            }),
            Self::Image(image) => Self::Image(ImageBox {
                frame: image.frame.scaled(scale_x, scale_y),
                stroke_width: by(image.stroke_width),
                corner_radius: by(image.corner_radius),
                ..image.clone()
            }),
            Self::Video(video) => Self::Video(VideoBox {
                frame: video.frame.scaled(scale_x, scale_y),
                stroke_width: by(video.stroke_width),
                corner_radius: by(video.corner_radius),
                ..video.clone()
            }),
            Self::LiveInput(live) => Self::LiveInput(LiveInputBox {
                frame: live.frame.scaled(scale_x, scale_y),
                stroke_width: by(live.stroke_width),
                corner_radius: by(live.corner_radius),
                ..live.clone()
            }),
            Self::Ellipse(ellipse) => Self::Ellipse(Ellipse {
                frame: ellipse.frame.scaled(scale_x, scale_y),
                stroke_width: by(ellipse.stroke_width),
                ..ellipse.clone()
            }),
            Self::Shape(shape) => Self::Shape(Shape {
                frame: shape.frame.scaled(scale_x, scale_y),
                stroke_width: by(shape.stroke_width),
                ..shape.clone()
            }),
            Self::Line(line) => Self::Line(line.scaled(scale_x, scale_y, scale)),
            // Its icon moves with the slide but keeps its size.
            Self::Audio(audio) => {
                let moved = audio.frame.scaled(scale_x, scale_y);
                Self::Audio(AudioBox {
                    frame: Frame {
                        width: audio.frame.width,
                        height: audio.frame.height,
                        ..moved
                    },
                    ..audio.clone()
                })
            }
        }
    }

    /// Whether the element is hidden (ADR-0005): drawn nowhere, never
    /// played, and not selectable in the editor.
    pub fn hidden(&self) -> bool {
        match self {
            Self::Text(text_box) => text_box.hidden,
            Self::Rectangle(rectangle) => rectangle.hidden,
            Self::Image(image) => image.hidden,
            Self::Ellipse(ellipse) => ellipse.hidden,
            Self::Shape(shape) => shape.hidden,
            Self::Video(video) => video.hidden,
            Self::Audio(audio) => audio.hidden,
            Self::LiveInput(live) => live.hidden,
            Self::Line(line) => line.hidden,
        }
    }

    /// Hides or shows the element.
    pub fn set_hidden(&mut self, hidden: bool) {
        match self {
            Self::Text(text_box) => text_box.hidden = hidden,
            Self::Rectangle(rectangle) => rectangle.hidden = hidden,
            Self::Image(image) => image.hidden = hidden,
            Self::Ellipse(ellipse) => ellipse.hidden = hidden,
            Self::Shape(shape) => shape.hidden = hidden,
            Self::Video(video) => video.hidden = hidden,
            Self::Audio(audio) => audio.hidden = hidden,
            Self::LiveInput(live) => live.hidden = hidden,
            Self::Line(line) => line.hidden = hidden,
        }
    }

    /// How it is cropped, if it can be (ADR-0006): pictures, videos and
    /// live pictures.
    pub fn crop(&self) -> Option<Crop> {
        match self {
            Self::Image(image) => Some(image.crop),
            Self::Video(video) => Some(video.crop),
            Self::LiveInput(live) if live.is_picture() => Some(live.crop),
            _ => None,
        }
    }

    /// Crops it like `crop` (nothing for elements that can't be): its box
    /// shrinks or grows, the picture staying where it is.
    pub fn set_crop(&mut self, crop: Crop) {
        let crop = crop.clamped();
        let Some(old) = self.crop() else {
            return;
        };
        let frame = old.reframe(*self.frame(), crop);
        *self.frame_mut() = frame;
        match self {
            Self::Image(image) => image.crop = crop,
            Self::Video(video) => video.crop = crop,
            Self::LiveInput(live) => live.crop = crop,
            _ => {}
        }
    }

    /// True for an element shown as a fixed-size icon only the operator
    /// sees: a sound (ADR-0012) or a live sound input (ADR-0013). It can be
    /// moved, but not resized or turned.
    pub fn is_icon(&self) -> bool {
        match self {
            Self::Audio(_) => true,
            Self::LiveInput(live) => live.kind == LiveKind::Audio,
            _ => false,
        }
    }

    /// Whether it can be turned, and resized as a box: not an icon, nor a
    /// line, whose points are moved instead.
    pub fn can_turn(&self) -> bool {
        !self.is_icon() && !matches!(self, Self::Line(_))
    }

    /// Where the element shows in the editor: its frame, or an icon's
    /// fixed-size square at its corner.
    pub fn shown_frame(&self) -> Frame {
        match self {
            Self::Audio(audio) => audio.icon_frame(),
            Self::LiveInput(live) if live.kind == LiveKind::Audio => live.icon_frame(),
            _ => *self.frame(),
        }
    }

    /// How far the element may be drawn past its frame, in slide pixels: a
    /// text box's shadow and letter outline, or a line's width, arrowheads
    /// and curves.
    pub fn overhang(&self) -> u32 {
        let text_box = match self {
            Self::Text(text_box) => text_box,
            Self::Line(line) => return line.overhang(),
            _ => return 0,
        };
        let outline = text_box.style.letter_outline;
        let shadow = text_box.style.shadow;
        let around = if outline.shows() { outline.width } else { 0 };
        if shadow.shows() {
            // The last trace of the blur is half as far again as its edge.
            around + shadow.distance + shadow.blur * 3 / 2 + 2
        } else {
            around
        }
    }

    /// The element's class name (ADR-0010); empty for none.
    pub fn class(&self) -> &str {
        match self {
            Self::Text(text_box) => &text_box.class,
            Self::Rectangle(rectangle) => &rectangle.class,
            Self::Image(image) => &image.class,
            Self::Ellipse(ellipse) => &ellipse.class,
            Self::Shape(shape) => &shape.class,
            Self::Video(video) => &video.class,
            Self::Audio(audio) => &audio.class,
            Self::LiveInput(live) => &live.class,
            Self::Line(line) => &line.class,
        }
    }

    /// Changes the element's class name.
    pub fn set_class(&mut self, class: String) {
        match self {
            Self::Text(text_box) => text_box.class = class,
            Self::Rectangle(rectangle) => rectangle.class = class,
            Self::Image(image) => image.class = class,
            Self::Ellipse(ellipse) => ellipse.class = class,
            Self::Shape(shape) => shape.class = class,
            Self::Video(video) => video.class = class,
            Self::Audio(audio) => audio.class = class,
            Self::LiveInput(live) => live.class = class,
            Self::Line(line) => line.class = class,
        }
    }
}
