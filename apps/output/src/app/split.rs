//! Displays split into several outputs (ADR-0003): which outputs each
//! window has, and where they are in it.

use crate::app::running::{Output, Running};
use crate::displays::ring;
use crate::gpu::frame_stats::FrameStats;
use model::DisplaySplit;
use protocol::SplitDisplay;
use std::collections::HashMap;
use std::time::Instant;

/// One output a window should have: its label, and its rectangle in the
/// window (left, top, width and height, in pixels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) label: String,
    pub(crate) rect: [u32; 4],
}

/// The outputs on a display of `size` pixels with `split`: those turned
/// on, left to right then top to bottom. None while it has no size.
pub(crate) fn place_outputs(display: &str, split: &DisplaySplit, size: (u32, u32)) -> Vec<Placed> {
    split
        .parts()
        .filter(|part| split.is_on(*part))
        .map(|part| Placed {
            label: split.part_label(display, part),
            rect: split.part_rect(part, size),
        })
        .filter(|placed| placed.rect[2] > 0 && placed.rect[3] > 0)
        .collect()
}

/// Where output `part` of a display with `split` is, as fractions of the
/// display (see [`ring::Area`]).
pub(crate) fn part_area(split: &DisplaySplit, part: (u8, u8)) -> ring::Area {
    let columns = f64::from(split.columns.max(1));
    let rows = f64::from(split.rows.max(1));
    [
        f64::from(part.0) / columns,
        f64::from(part.1) / rows,
        1.0 / columns,
        1.0 / rows,
    ]
}

/// The display `label` is on with `splits`, and its part of it (see
/// [`Running::place_of`]).
pub(crate) fn place_of(
    splits: &HashMap<String, DisplaySplit>,
    label: &str,
) -> (String, ring::Area) {
    splits
        .iter()
        .find_map(|(display, split)| {
            let part = split
                .parts()
                .find(|part| split.part_label(display, *part) == label)?;
            Some((display.clone(), part_area(split, part)))
        })
        .unwrap_or_else(|| (label.to_string(), ring::WHOLE))
}

impl Running {
    /// The display `label` is on, and its part of it: a display's own
    /// label is all of it, an output's label its part of its display.
    pub(crate) fn place_of(&self, label: &str) -> (String, ring::Area) {
        place_of(&self.splits, label)
    }

    /// The operator changed how displays are split.
    pub(crate) fn set_display_splits(&mut self, splits: Vec<SplitDisplay>) {
        let splits: HashMap<String, DisplaySplit> = splits
            .into_iter()
            .filter(|split| split.split.is_split())
            .map(|split| (split.display, split.split))
            .collect();
        if splits == self.splits {
            return;
        }
        self.splits = splits;
        if self.arrange_outputs() {
            self.sizes_changed();
            // An output turned off lets go of the cameras only it showed.
            self.refresh_live_pool();
            self.update(Instant::now());
        }
    }

    /// Gives each window the outputs its split and size call for, keeping
    /// those already there (with what they show) when they didn't move.
    /// Returns true if any output came, went or changed size.
    pub(crate) fn arrange_outputs(&mut self) -> bool {
        let Some(gpu) = &self.gpu else {
            return false;
        };
        let mut old = std::mem::take(&mut self.outputs);
        let mut changed = false;
        for window in &self.windows {
            let split = self.splits.get(&window.label).cloned().unwrap_or_default();
            for placed in place_outputs(&window.label, &split, window.target.size()) {
                let [left, top, width, height] = placed.rect;
                let kept = old.iter().position(|output| {
                    output.label == placed.label && output.display == window.label
                });
                let output = match kept {
                    Some(index) => {
                        let mut output = old.swap_remove(index);
                        output.origin = (left, top);
                        if output.surface.resize(width, height) {
                            output.showing = None;
                            changed = true;
                        }
                        output
                    }
                    None => {
                        changed = true;
                        Output {
                            label: placed.label,
                            display: window.label.clone(),
                            window: window.window.clone(),
                            origin: (left, top),
                            surface: gpu.output_surface((width, height), window.target.format()),
                            showing: None,
                            transition: None,
                            prop_transitions: Vec::new(),
                            animating: false,
                            moving: false,
                            pointer_until: None,
                            pointer_position: None,
                            composer: None,
                            stats: self
                                .label_renderer
                                .is_some()
                                .then(|| FrameStats::new(Instant::now())),
                        }
                    }
                };
                self.outputs.push(output);
            }
            window.window.request_redraw();
        }
        changed |= !old.is_empty();
        if changed {
            self.close_orphan_previews();
        }
        changed
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/split.rs"]
mod tests;
