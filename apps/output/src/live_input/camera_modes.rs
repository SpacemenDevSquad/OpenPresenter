//! Picking the size and speed a camera runs at.

use gstreamer as gst;

/// A camera mode: a size and frame rate it can give pictures at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mode {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Pictures a second.
    pub(crate) rate: gst::Fraction,
}

impl Mode {
    fn per_second(&self) -> f64 {
        f64::from(self.rate.numer()) / f64::from(self.rate.denom().max(1))
    }
}

/// The modes a camera offers in plain memory (not ones only for OpenGL),
/// each at its fastest rate up to 60 a second.
pub(crate) fn modes_of(caps: &gst::Caps) -> Vec<Mode> {
    let mut modes = Vec::new();
    for (structure, features) in caps.iter_with_features() {
        if structure.name() != "video/x-raw"
            || !(features.is_any() || features.contains("memory:SystemMemory"))
        {
            continue;
        }
        let (Ok(width), Ok(height)) = (
            structure.get::<i32>("width"),
            structure.get::<i32>("height"),
        ) else {
            continue;
        };
        let rates: Vec<gst::Fraction> =
            if let Ok(rate) = structure.get::<gst::Fraction>("framerate") {
                vec![rate]
            } else if let Ok(range) = structure.get::<gst::FractionRange>("framerate") {
                vec![range.min(), range.max()]
            } else if let Ok(list) = structure.get::<gst::List>("framerate") {
                list.iter()
                    .filter_map(|value| value.get::<gst::Fraction>().ok())
                    .collect()
            } else {
                Vec::new()
            };
        let sixty = gst::Fraction::new(60, 1);
        let Some(rate) = rates
            .into_iter()
            .filter(|rate| *rate <= sixty && rate.numer() > 0)
            .max()
        else {
            continue;
        };
        if let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) {
            modes.push(Mode {
                width,
                height,
                rate,
            });
        }
    }
    modes
}

/// The mode that suits an element shown at `shown` best: the shape closest
/// to its own (so nothing is squeezed), then the smallest that is still at
/// least as large as it is shown (or else the largest), then the fastest.
pub(crate) fn best_mode(modes: &[Mode], shown: (u32, u32)) -> Option<Mode> {
    let (shown_width, shown_height) = (shown.0.max(1), shown.1.max(1));
    let wanted = f64::from(shown_width) / f64::from(shown_height);
    // How far a mode's shape is from the element's, in steps of 2%: shapes
    // that close count as the same.
    let shape = |mode: &Mode| {
        let ratio = f64::from(mode.width) / f64::from(mode.height.max(1));
        ((ratio / wanted).ln().abs() / 0.02).floor() as u64
    };
    let large_enough = |mode: &Mode| mode.width >= shown_width && mode.height >= shown_height;
    let area = |mode: &Mode| u64::from(mode.width) * u64::from(mode.height);
    modes.iter().copied().min_by(|a, b| {
        shape(a)
            .cmp(&shape(b))
            .then_with(|| match (large_enough(a), large_enough(b)) {
                (true, true) => area(a).cmp(&area(b)),
                (false, false) => area(b).cmp(&area(a)),
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
            })
            .then_with(|| b.per_second().total_cmp(&a.per_second()))
    })
}

#[cfg(test)]
#[path = "../../tests/unit/live_input/camera_modes.rs"]
mod tests;
