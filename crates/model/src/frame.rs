//! The size of a slide, and where things are on it.

use serde::{Deserialize, Serialize};

/// The size slides are designed at, in slide pixels (ADR-0005).
///
/// Each presentation and library deck has one. Text box positions and font
/// sizes are in these pixels; a screen of another size scales the slide,
/// and a screen of another shape shows black bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlideSize {
    /// Width in slide pixels.
    pub width: u32,
    /// Height in slide pixels.
    pub height: u32,
}

impl SlideSize {
    /// 16:9, the default.
    pub const WIDESCREEN: Self = Self {
        width: 1920,
        height: 1080,
    };
    /// 16:10.
    pub const WIDE: Self = Self {
        width: 1920,
        height: 1200,
    };
    /// 4:3, for older projectors.
    pub const STANDARD: Self = Self {
        width: 1440,
        height: 1080,
    };
    /// The sizes the editor offers, with their names.
    pub const PRESETS: [(&'static str, Self); 3] = [
        ("16:9", Self::WIDESCREEN),
        ("16:10", Self::WIDE),
        ("4:3", Self::STANDARD),
    ];
}

impl Default for SlideSize {
    fn default() -> Self {
        Self::WIDESCREEN
    }
}

/// Where an element sits on its slide, in slide pixels from the slide's
/// top-left corner. An element may reach past the slide's edges.
///
/// A turned element (`rotation`, ADR-0005) is this box turned
/// about its center: `x`, `y`, `width` and `height` are the box before
/// turning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Frame {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width (at least 1).
    pub width: u32,
    /// Height (at least 1).
    pub height: u32,
    /// How far the element is turned clockwise about its center, in whole
    /// degrees (0 to 359). Sounds are never turned.
    #[serde(default)]
    pub rotation: i32,
}

impl Frame {
    /// A frame of `width` x `height` centered on a slide of `size`.
    pub fn centered(size: SlideSize, width: u32, height: u32) -> Self {
        Self {
            x: (i64::from(size.width) - i64::from(width)) as i32 / 2,
            y: (i64::from(size.height) - i64::from(height)) as i32 / 2,
            width: width.max(1),
            height: height.max(1),
            rotation: 0,
        }
    }

    /// The frame stretched by `scale_x` and `scale_y` (still turned as far).
    pub(crate) fn scaled(self, scale_x: f64, scale_y: f64) -> Self {
        Self {
            x: (f64::from(self.x) * scale_x).round() as i32,
            y: (f64::from(self.y) * scale_y).round() as i32,
            width: ((f64::from(self.width) * scale_x).round() as u32).max(1),
            height: ((f64::from(self.height) * scale_y).round() as u32).max(1),
            rotation: self.rotation,
        }
    }

    /// Whether the element is turned.
    pub fn is_rotated(&self) -> bool {
        self.rotation.rem_euclid(360) != 0
    }

    /// The upright box around the turned frame (itself when not turned),
    /// for snapping and for selecting with a dragged box.
    pub fn bounds(&self) -> Frame {
        if !self.is_rotated() {
            return *self;
        }
        let radians = f64::from(self.rotation).to_radians();
        let (sin, cos) = (radians.sin().abs(), radians.cos().abs());
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        let bounds_width = width * cos + height * sin;
        let bounds_height = width * sin + height * cos;
        let center_x = f64::from(self.x) + width / 2.0;
        let center_y = f64::from(self.y) + height / 2.0;
        Frame {
            x: (center_x - bounds_width / 2.0).round() as i32,
            y: (center_y - bounds_height / 2.0).round() as i32,
            width: (bounds_width.round() as u32).max(1),
            height: (bounds_height.round() as u32).max(1),
            rotation: 0,
        }
    }
}

/// `degrees` as a turn between 0 and 359.
pub fn normalized_rotation(degrees: i32) -> i32 {
    degrees.rem_euclid(360)
}

#[cfg(test)]
#[path = "../tests/unit/frame.rs"]
mod tests;
