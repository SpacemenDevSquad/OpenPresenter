//! Videos on a slide, and the parts of them that play.

use crate::color::Color;
use crate::elements::crop::Crop;
use crate::elements::image::ImageBox;
use crate::elements::shapes::StrokeStyle;
use crate::frame::{Frame, SlideSize};
use crate::stored_media::{ImageId, MediaId};
use serde::{Deserialize, Serialize};

/// A video on a slide (ADR-0011), stretched to its frame, with the
/// background and outline every element has.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoBox {
    /// Where the video is.
    pub frame: Frame,
    /// Which video file.
    pub media: MediaId,
    /// Start again at the end (motion backgrounds); otherwise the last
    /// frame stays.
    pub looping: bool,
    /// Background color behind the video.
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
    #[serde(default)]
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
    /// How bright it plays, in percent (ADR-0011): 50 is as recorded, 0
    /// black, 100 twice as bright (for dim projectors).
    #[serde(default = "VideoBox::natural_brightness")]
    pub brightness: u32,
    /// Where it starts playing, in milliseconds from the video's beginning
    /// (ADR-0011). 0 plays from the beginning.
    #[serde(default)]
    pub start_ms: u64,
    /// Where it stops (or loops back to `start_ms`), in milliseconds from
    /// the video's beginning (ADR-0011). `None` plays to the end.
    #[serde(default)]
    pub end_ms: Option<u64>,
    /// Parts left out while it plays (ADR-0011), in order, not
    /// overlapping.
    #[serde(default)]
    pub skips: Vec<VideoSkip>,
    /// How loud its sound plays, in percent (ADR-0011): 50 is as recorded,
    /// 0 silent, 100 twice as loud.
    #[serde(default = "VideoBox::natural_volume")]
    pub volume: u32,
}

/// How a video or sound plays: what the Playback window sets (ADR-0011, ADR-0012).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playback {
    /// Where it starts, in milliseconds.
    pub start_ms: u64,
    /// Where it stops; `None` at the end.
    pub end_ms: Option<u64>,
    /// Parts left out.
    pub skips: Vec<VideoSkip>,
    /// Start again at the end.
    pub looping: bool,
    /// How loud, in percent: 50 as recorded.
    pub volume: u32,
}

/// A part of a video that is skipped while it plays (ADR-0011), in
/// milliseconds from the video's beginning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoSkip {
    /// Where the skip begins.
    pub start_ms: u64,
    /// Where it ends: playing carries on from here.
    pub end_ms: u64,
}

/// The parts of a video that play, in order (ADR-0011): from `start_ms` to
/// `end_ms` (`None`: the video's end), without the `skips`. Each part is a
/// start and an end (`None`: the video's end). Skips outside the played
/// part, or overlapping, are allowed; a video that is all skipped plays
/// nothing (an empty list).
pub fn play_parts(
    start_ms: u64,
    end_ms: Option<u64>,
    skips: &[VideoSkip],
) -> Vec<(u64, Option<u64>)> {
    let mut skips: Vec<VideoSkip> = skips
        .iter()
        .copied()
        .filter(|skip| skip.end_ms > skip.start_ms)
        .collect();
    skips.sort_by_key(|skip| skip.start_ms);
    let before_end = |ms: u64| end_ms.is_none_or(|end| ms < end);
    let mut parts = Vec::new();
    let mut from = start_ms;
    for skip in skips {
        if skip.end_ms <= from {
            continue;
        }
        if !before_end(skip.start_ms) {
            break;
        }
        if skip.start_ms > from {
            parts.push((from, Some(skip.start_ms)));
        }
        from = skip.end_ms;
    }
    if before_end(from) {
        parts.push((from, end_ms));
    }
    parts
}

impl VideoBox {
    /// The brightness a video plays at as recorded: 50%.
    pub const NATURAL_BRIGHTNESS: u32 = 50;

    fn natural_brightness() -> u32 {
        Self::NATURAL_BRIGHTNESS
    }

    /// The volume a video plays at as recorded: 50%.
    pub const NATURAL_VOLUME: u32 = 50;

    pub(crate) fn natural_volume() -> u32 {
        Self::NATURAL_VOLUME
    }

    /// How much its sound is multiplied by: 1.0 at 50%, 0.0 at 0%, 2.0 at
    /// 100%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(Self::NATURAL_VOLUME)
    }

    /// How much its colors are multiplied by: 1.0 at 50%, 0.0 at 0%, 2.0
    /// at 100%.
    pub fn brightness_factor(&self) -> f32 {
        self.brightness.min(100) as f32 / Self::NATURAL_BRIGHTNESS as f32
    }

    /// A video of `width` x `height` pixels, centered on a slide of `size`
    /// and as large as fits in 60% of it, keeping its shape, like a new
    /// picture.
    pub fn new_on(size: SlideSize, media: MediaId, width: u32, height: u32) -> Self {
        let picture = ImageBox::new_on(size, ImageId(String::new()), width, height);
        Self {
            frame: picture.frame,
            media,
            looping: false,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            brightness: Self::NATURAL_BRIGHTNESS,
            start_ms: 0,
            end_ms: None,
            skips: Vec::new(),
            volume: Self::NATURAL_VOLUME,
            hidden: false,
            crop: Crop::NONE,
        }
    }

    /// The parts that play, in order ([`play_parts`]).
    pub fn play_parts(&self) -> Vec<(u64, Option<u64>)> {
        play_parts(self.start_ms, self.end_ms, &self.skips)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/video.rs"]
mod tests;
