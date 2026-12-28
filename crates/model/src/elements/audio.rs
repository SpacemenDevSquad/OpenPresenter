//! Sounds on a slide.

use crate::elements::video::{VideoBox, VideoSkip, play_parts};
use crate::frame::{Frame, SlideSize};
use crate::stored_media::MediaId;
use crate::tag::Tag;
use serde::{Deserialize, Serialize};

/// A sound on a slide (ADR-0012). It plays (through Settings → Audio →
/// Audio Output) while its slide is live and stops when it leaves; the same
/// sound on the next slide carries on. The operator shows it as a small
/// icon at `frame`, which can be moved but not resized; the output never
/// draws it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioBox {
    /// Where its icon is; always [`AudioBox::ICON_SIZE`] square.
    pub frame: Frame,
    /// Which sound file.
    pub media: MediaId,
    /// Start again at the end.
    pub looping: bool,
    /// Where it starts playing, in milliseconds (ADR-0011).
    pub start_ms: u64,
    /// Where it stops; `None` at the end (ADR-0011).
    pub end_ms: Option<u64>,
    /// Parts left out (ADR-0011).
    pub skips: Vec<VideoSkip>,
    /// How loud, in percent: 50 is as recorded (ADR-0011).
    pub volume: u32,
    /// The element's class name, for macros (ADR-0010). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0005): drawn nowhere and
    /// never played; the editor can't select or move it.
    pub hidden: bool,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl AudioBox {
    /// The icon's size, in slide pixels (on a 1920-wide slide).
    pub const ICON_SIZE: u32 = 240;

    /// Where its icon is drawn: at `frame`'s corner, always
    /// [`Self::ICON_SIZE`] square (sounds saved when the icon was smaller
    /// show at today's size).
    pub fn icon_frame(&self) -> Frame {
        Frame {
            width: Self::ICON_SIZE,
            height: Self::ICON_SIZE,
            ..self.frame
        }
    }

    /// A sound, its icon in the middle of a slide of `size`.
    pub fn new_on(size: SlideSize, media: MediaId) -> Self {
        let side = Self::ICON_SIZE;
        Self {
            tag: Tag::new(),
            frame: Frame {
                x: (size.width.saturating_sub(side) / 2) as i32,
                y: (size.height.saturating_sub(side) / 2) as i32,
                width: side,
                height: side,
                rotation: 0,
            },
            media,
            looping: false,
            start_ms: 0,
            end_ms: None,
            skips: Vec::new(),
            volume: VideoBox::NATURAL_VOLUME,
            class: String::new(),
            hidden: false,
        }
    }

    /// The parts that play, in order ([`play_parts`]).
    pub fn play_parts(&self) -> Vec<(u64, Option<u64>)> {
        play_parts(self.start_ms, self.end_ms, &self.skips)
    }

    /// How much its sound is multiplied by: 1.0 at 50%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(VideoBox::NATURAL_VOLUME)
    }
}
