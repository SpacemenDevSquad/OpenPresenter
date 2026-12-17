//! Cropping pictures and videos.

use crate::frame::Frame;
use serde::{Deserialize, Serialize};

/// How much of a picture, video or live picture is cut off on each side
/// (ADR-0006), in hundredths of a percent of its whole size: 1000 is 10%.
/// The element's frame is what is left, so cropping shrinks the box and
/// the picture stays where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Crop {
    /// Cut off the left side.
    pub left: u32,
    /// Cut off the top.
    pub top: u32,
    /// Cut off the right side.
    pub right: u32,
    /// Cut off the bottom.
    pub bottom: u32,
}

impl Crop {
    /// Nothing cut off.
    pub const NONE: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    /// The whole size, in the crop's units (100%).
    pub const WHOLE: u32 = 10_000;

    /// At least this much of each direction stays (1%).
    pub const LEAST_LEFT: u32 = 100;

    /// True if nothing is cut off.
    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }

    /// This crop with at least [`Self::LEAST_LEFT`] left of each direction:
    /// a side that would cut too much is cut less.
    pub fn clamped(self) -> Self {
        let most = Self::WHOLE - Self::LEAST_LEFT;
        let left = self.left.min(most);
        let top = self.top.min(most);
        Self {
            left,
            top,
            right: self.right.min(most - left),
            bottom: self.bottom.min(most - top),
        }
    }

    /// The part left, as fractions of the whole: left, top, right and
    /// bottom cut off (0.0 to 1.0).
    pub fn fractions(&self) -> [f32; 4] {
        let whole = Self::WHOLE as f32;
        [
            self.left as f32 / whole,
            self.top as f32 / whole,
            self.right as f32 / whole,
            self.bottom as f32 / whole,
        ]
    }

    /// The whole picture's place for an element at `frame` cropped like
    /// this: left, top, width, height, in the frame's units, upright (the
    /// frame's turn applies to it too).
    pub fn whole(&self, frame: Frame) -> [f64; 4] {
        let [left, top, right, bottom] = self.fractions().map(f64::from);
        let width = f64::from(frame.width) / (1.0 - left - right).max(0.01);
        let height = f64::from(frame.height) / (1.0 - top - bottom).max(0.01);
        [
            f64::from(frame.x) - width * left,
            f64::from(frame.y) - height * top,
            width,
            height,
        ]
    }

    /// The frame an element at `frame`, cropped like this, has once it is
    /// cropped like `new` instead: the picture stays where it is (also
    /// when the element is turned), and only the box changes.
    pub fn reframe(&self, frame: Frame, new: Crop) -> Frame {
        let new = new.clamped();
        let [_, _, whole_width, whole_height] = self.whole(frame);
        let [old_left, old_top, old_right, old_bottom] = self.fractions().map(f64::from);
        let [left, top, right, bottom] = new.fractions().map(f64::from);
        let width = (whole_width * (1.0 - left - right)).round().max(1.0);
        let height = (whole_height * (1.0 - top - bottom)).round().max(1.0);
        // How far the box's center moves, in its own (unturned) directions.
        let shift_x = whole_width * ((left - old_left) - (right - old_right)) / 2.0;
        let shift_y = whole_height * ((top - old_top) - (bottom - old_bottom)) / 2.0;
        let angle = f64::from(frame.rotation).to_radians();
        let (sin, cos) = angle.sin_cos();
        let center_x =
            f64::from(frame.x) + f64::from(frame.width) / 2.0 + shift_x * cos - shift_y * sin;
        let center_y =
            f64::from(frame.y) + f64::from(frame.height) / 2.0 + shift_x * sin + shift_y * cos;
        Frame {
            x: (center_x - width / 2.0).round() as i32,
            y: (center_y - height / 2.0).round() as i32,
            width: width as u32,
            height: height as u32,
            rotation: frame.rotation,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/elements/crop.rs"]
mod tests;
