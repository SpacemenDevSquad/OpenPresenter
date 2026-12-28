//! Cameras, screens and sound inputs on a slide.

use crate::color::Color;
use crate::elements::audio::AudioBox;
use crate::elements::crop::Crop;
use crate::elements::image::ImageBox;
use crate::elements::shapes::StrokeStyle;
use crate::elements::video::VideoBox;
use crate::frame::{Frame, SlideSize};
use crate::stored_media::ImageId;
use crate::tag::Tag;
use serde::{Deserialize, Serialize};

/// A camera, capture card, sound input or display, as the system names it
/// (ADR-0013).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InputDevice {
    /// The system's own id for it, the same on every run: what finds it.
    pub id: String,
    /// What the user sees, such as "FaceTime HD Camera"; kept so the
    /// editor can name it while it isn't plugged in.
    pub name: String,
}

/// A live input on a slide (ADR-0013): a camera or capture card,
/// a sound input, or a display of this computer. It starts with no type;
/// the editor's CONFIG section chooses one. The output engine shows (or
/// plays) it while its slide is live; the operator shows a placeholder, or
/// for sound a small microphone icon only the operator sees. A source that
/// isn't plugged in shows (or plays) nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiveInputBox {
    /// Where the picture is; a sound's icon is at its corner, always
    /// [`AudioBox::ICON_SIZE`] square.
    pub frame: Frame,
    /// What it takes in.
    pub kind: LiveKind,
    /// Which camera, sound input or display (`None` until one is chosen).
    /// A display is named by its label, as the output engine gives it.
    pub source: Option<InputDevice>,
    /// How bright a picture shows, in percent: 50 as it comes in (like a
    /// video's, ADR-0011).
    pub brightness: u32,
    /// How loud a sound plays, in percent: 50 as it comes in (ADR-0011).
    pub volume: u32,
    /// A display capture shows the mouse pointer.
    pub show_pointer: bool,
    /// Background color behind the picture.
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// How much of each side is cut off (ADR-0006); none to start.
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0005).
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

/// What a [`LiveInputBox`] takes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum LiveKind {
    /// Nothing chosen yet: it shows nothing on the outputs.
    #[default]
    None,
    /// A camera or capture card's picture.
    Video,
    /// A sound input (a microphone, or a capture card's sound).
    Audio,
    /// A display of this computer.
    Display,
}

impl LiveKind {
    /// In the order of the editor's Input menu.
    pub const ALL: [Self; 4] = [Self::None, Self::Video, Self::Audio, Self::Display];

    /// Its place in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or_default()
    }
}

impl LiveInputBox {
    /// A live input with no type yet, 16:9, centered on a slide of `size`
    /// and as large as fits in 60% of it, like a new video.
    pub fn new_on(size: SlideSize) -> Self {
        let picture = ImageBox::new_on(size, ImageId(String::new()), 16, 9);
        Self {
            tag: Tag::new(),
            frame: picture.frame,
            kind: LiveKind::None,
            source: None,
            brightness: VideoBox::NATURAL_BRIGHTNESS,
            volume: VideoBox::NATURAL_VOLUME,
            show_pointer: false,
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

    /// True for a picture: a camera or a display.
    pub fn is_picture(&self) -> bool {
        matches!(self.kind, LiveKind::Video | LiveKind::Display)
    }

    /// Where its icon is drawn when it takes in sound: at `frame`'s corner,
    /// [`AudioBox::ICON_SIZE`] square, like a sound's.
    pub fn icon_frame(&self) -> Frame {
        Frame {
            width: AudioBox::ICON_SIZE,
            height: AudioBox::ICON_SIZE,
            rotation: 0,
            ..self.frame
        }
    }

    /// How much its sound is multiplied by: 1.0 at 50%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(VideoBox::NATURAL_VOLUME)
    }

    /// How much its colors are multiplied by: 1.0 at 50%.
    pub fn brightness_factor(&self) -> f32 {
        self.brightness.min(100) as f32 / VideoBox::NATURAL_BRIGHTNESS as f32
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/live_input.rs"]
mod tests;
