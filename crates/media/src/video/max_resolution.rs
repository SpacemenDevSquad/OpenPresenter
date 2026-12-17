//! The largest a stored video can be.

use crate::video::probe::Probe;

/// The largest a stored video can be (Settings → Video → Set max imported
/// video resolution, ADR-0011), by its shorter side: 2160 lines (4K, the
/// largest kept, as for pictures), 1440, 1080, 720 or 480. Either way
/// round: a 1080 limit keeps landscape videos within 1920 × 1080 and
/// portrait ones within 1080 × 1920.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxResolution(pub(crate) u32);

impl MaxResolution {
    /// 4K: the largest any video is kept, and the limit unless the user
    /// sets a smaller one.
    pub const UHD: Self = Self(2160);

    /// The limits offered, largest first.
    pub const CHOICES: [Self; 5] = [Self(2160), Self(1440), Self(1080), Self(720), Self(480)];

    /// The limit with this many lines (its shorter side), if offered.
    pub fn from_lines(lines: u32) -> Option<Self> {
        Self::CHOICES.into_iter().find(|choice| choice.0 == lines)
    }

    /// Its shorter side, in pixels: 2160, 1440, 1080, 720 or 480.
    pub fn lines(self) -> u32 {
        self.0
    }

    /// What it is called: "4K (2160p)", "1080p"…
    pub fn name(self) -> String {
        match self.0 {
            2160 => "4K (2160p)".into(),
            lines => format!("{lines}p"),
        }
    }

    /// Its longer and shorter sides (16:9; 480p is 854 × 480).
    fn sides(self) -> (u32, u32) {
        let long = (self.0 * 16).div_ceil(9);
        (long + long % 2, self.0)
    }
}

pub(crate) fn fits(probe: &Probe, max: MaxResolution) -> bool {
    stored_size(probe.width, probe.height, max) == (probe.width, probe.height)
}

/// The size a video is stored at: shrunk (never enlarged) to fit `max`
/// either way round, keeping its shape, with even sides (H.264 needs them).
pub(crate) fn stored_size(width: u32, height: u32, max: MaxResolution) -> (u32, u32) {
    let (long, short) = max.sides();
    let (max_width, max_height) = if width >= height {
        (long, short)
    } else {
        (short, long)
    };
    if width <= max_width && height <= max_height {
        return (width, height);
    }
    let scale =
        (f64::from(max_width) / f64::from(width)).min(f64::from(max_height) / f64::from(height));
    let even = |side: u32| ((f64::from(side) * scale / 2.0).round() as u32 * 2).max(2);
    (even(width), even(height))
}

#[cfg(test)]
#[path = "../../tests/unit/video/max_resolution.rs"]
mod tests;
