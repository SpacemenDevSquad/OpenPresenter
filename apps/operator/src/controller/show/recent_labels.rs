//! The last 10 labels the user set (ADR-0005), for Set Label in the slides'
//! right-click menu: one per name, newest first, with the color it had
//! last. Imported labels don't count. Kept in `settings`, one per line: the
//! color, a space and the name.

use crate::controller::Controller;
use crate::ui;
use model::{Color, SlideLabel, title_key};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;
use std::time::Duration;

/// Settings key: the recent labels.
const RECENT_SETTING: &str = "labels.recent";

/// How many the menu lists.
const MAX_RECENT: usize = 10;

/// How long after the last change of color it is saved: dragging in the
/// color square changes it many times a second.
const SAVE_COLOR_AFTER: Duration = Duration::from_millis(500);

/// The size of the picture of a color, in pixels: twice what a menu shows,
/// for sharp displays.
const PICTURE_SIZE: u32 = 36;

/// The square in it, and how round its corners are.
const SWATCH_SIZE: f32 = 26.0;

const CORNER: f32 = 6.0;

impl Controller {
    /// Starting: reads them, for the menu.
    pub(crate) fn load_recent_labels(&mut self) {
        self.recent_labels = self
            .database()
            .and_then(|database| database.setting(RECENT_SETTING).ok().flatten())
            .map(|list| parse(&list))
            .unwrap_or_default();
        self.show_recent_labels();
    }

    /// `label` was used: it comes first.
    pub(crate) fn remember_label(&mut self, label: &SlideLabel) {
        let list = std::mem::take(&mut self.recent_labels);
        self.recent_labels = with_first(list, label);
        self.save_recent_labels();
        self.show_recent_labels();
    }

    /// The color of `label` was changed: if it is listed, it has the new
    /// color there too, in the same place.
    pub(crate) fn recolor_recent_label(&mut self, label: &SlideLabel) {
        let key = title_key(&label.name);
        let Some(known) = self
            .recent_labels
            .iter_mut()
            .find(|known| title_key(&known.name) == key)
        else {
            return;
        };
        known.color = label.color;
        self.show_recent_labels();
        self.recent_labels_timer
            .start(slint::TimerMode::SingleShot, SAVE_COLOR_AFTER, || {
                crate::controller::with_controller(|c| c.save_recent_labels());
            });
    }

    fn save_recent_labels(&self) {
        self.save_setting(RECENT_SETTING, &join(&self.recent_labels));
    }

    fn show_recent_labels(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows: Vec<_> = self
            .recent_labels
            .iter()
            .map(|label| ui::RecentLabel {
                name: label.name.as_str().into(),
                swatch: swatch(label.color),
            })
            .collect();
        ui.global::<ui::SlideLabels>()
            .set_recent(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
}

/// The labels from their setting. A line that isn't one is left out.
fn parse(list: &str) -> Vec<SlideLabel> {
    list.lines()
        .filter_map(|line| {
            let (color, name) = line.split_once(' ')?;
            Some(SlideLabel {
                name: name.to_string(),
                color: Color::from_hex(color)?,
            })
        })
        .take(MAX_RECENT)
        .collect()
}

/// The labels as their setting.
fn join(list: &[SlideLabel]) -> String {
    list.iter()
        .map(|label| format!("{} {}", label.color.to_hex(), label.name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `list` with `label` first, in place of one with the same name, at most
/// [`MAX_RECENT`] long.
fn with_first(mut list: Vec<SlideLabel>, label: &SlideLabel) -> Vec<SlideLabel> {
    let key = title_key(&label.name);
    list.retain(|known| title_key(&known.name) != key);
    list.insert(0, label.clone());
    list.truncate(MAX_RECENT);
    list
}

/// A small square of `color` with round corners, in the middle of a picture
/// as tall as a menu's row.
fn swatch(color: Color) -> Image {
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(PICTURE_SIZE, PICTURE_SIZE);
    let middle = PICTURE_SIZE as f32 / 2.0;
    // Where the round corners start, from the middle.
    let straight = SWATCH_SIZE / 2.0 - CORNER;
    for (index, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let across = ((index as u32 % PICTURE_SIZE) as f32 + 0.5 - middle).abs() - straight;
        let down = ((index as u32 / PICTURE_SIZE) as f32 + 0.5 - middle).abs() - straight;
        let outside = across.max(0.0).hypot(down.max(0.0)) - CORNER;
        let covered = (0.5 - outside).clamp(0.0, 1.0);
        *pixel = Rgba8Pixel {
            r: color.red,
            g: color.green,
            b: color.blue,
            a: (f32::from(color.alpha) * covered) as u8,
        };
    }
    Image::from_rgba8(pixels)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/show/recent_labels.rs"]
mod tests;
