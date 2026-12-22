//! Splitting one display into several outputs: a grid of equal parts, for
//! a video splitter that the computer sees as one display (ADR-0003).

use serde::{Deserialize, Serialize};

/// The most columns, and the most rows, a display splits into.
pub const MAX_SPLIT: u8 = 4;

/// How a display is split into outputs: a grid of equal parts, each shown
/// as an output of its own unless turned off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySplit {
    /// Outputs side by side, 1 to [`MAX_SPLIT`].
    pub columns: u8,
    /// Outputs one above another, 1 to [`MAX_SPLIT`].
    pub rows: u8,
    /// Outputs turned off, by (column, row) from the top-left, from 0.
    /// They show black and cost nothing.
    pub off: Vec<(u8, u8)>,
}

impl Default for DisplaySplit {
    fn default() -> Self {
        Self {
            columns: 1,
            rows: 1,
            off: Vec::new(),
        }
    }
}

impl DisplaySplit {
    /// True if the display is split into more than one output.
    pub fn is_split(&self) -> bool {
        self.columns > 1 || self.rows > 1
    }

    /// Adds a column ("split horizontally"). Returns false at the most.
    pub fn add_column(&mut self) -> bool {
        if self.columns >= MAX_SPLIT {
            return false;
        }
        self.columns += 1;
        true
    }

    /// Adds a row ("split vertically"). Returns false at the most.
    pub fn add_row(&mut self) -> bool {
        if self.rows >= MAX_SPLIT {
            return false;
        }
        self.rows += 1;
        true
    }

    /// Removes the right column. Returns false with only one.
    pub fn remove_column(&mut self) -> bool {
        if self.columns <= 1 {
            return false;
        }
        self.columns -= 1;
        let columns = self.columns;
        self.off.retain(|(column, _)| *column < columns);
        true
    }

    /// Removes the bottom row. Returns false with only one.
    pub fn remove_row(&mut self) -> bool {
        if self.rows <= 1 {
            return false;
        }
        self.rows -= 1;
        let rows = self.rows;
        self.off.retain(|(_, row)| *row < rows);
        true
    }

    /// Whether the output at (column, row) is shown.
    pub fn is_on(&self, part: (u8, u8)) -> bool {
        part.0 < self.columns && part.1 < self.rows && !self.off.contains(&part)
    }

    /// Turns the output at (column, row) on or off.
    pub fn set_on(&mut self, part: (u8, u8), on: bool) {
        self.off.retain(|off| *off != part);
        if !on && part.0 < self.columns && part.1 < self.rows {
            self.off.push(part);
            self.off
                .sort_unstable_by_key(|(column, row)| (*row, *column));
        }
    }

    /// Every output's (column, row), left to right, then top to bottom.
    pub fn parts(&self) -> impl Iterator<Item = (u8, u8)> + '_ {
        (0..self.rows).flat_map(move |row| (0..self.columns).map(move |column| (column, row)))
    }

    /// Where the output at (column, row) is on a display of `size` pixels:
    /// left, top, width and height. The parts meet exactly, whatever the
    /// size.
    pub fn part_rect(&self, part: (u8, u8), size: (u32, u32)) -> [u32; 4] {
        let edge = |index: u8, count: u8, length: u32| {
            (u64::from(index) * u64::from(length) / u64::from(count.max(1))) as u32
        };
        let left = edge(part.0, self.columns, size.0);
        let right = edge(part.0 + 1, self.columns, size.0);
        let top = edge(part.1, self.rows, size.1);
        let bottom = edge(part.1 + 1, self.rows, size.1);
        [left, top, right - left, bottom - top]
    }

    /// The label of the output at (column, row) of display `display`, which
    /// stands for it everywhere a display's label does. An unsplit display's
    /// one output keeps the display's own label.
    pub fn part_label(&self, display: &str, part: (u8, u8)) -> String {
        if self.is_split() {
            format!("{display} ({},{})", part.0 + 1, part.1 + 1)
        } else {
            display.to_string()
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/display_split.rs"]
mod tests;
