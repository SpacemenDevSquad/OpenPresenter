//! The slide sizes every Aspect ratio menu offers (ADR-0005): the presets,
//! then the user's own from Settings → Deck's Create New Ratio, made from
//! a ratio (16:8), a resolution (1920 × 1080), or a display's or output's
//! resolution, copied once.
//!
//! They are kept in the operator's settings, one per line. Like the
//! presets, each is 1080 slide pixels tall, so font sizes mean the same
//! whatever the shape, and each is named by its shape to one ("2.35:1").
//! Deleting one changes no deck: a deck keeps its size, and the menus
//! show it blank.

use crate::controller::Controller;
use crate::ui;
use model::SlideSize;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

/// Settings key of the user's slide sizes: one per line, as "2160x1080".
const SETTING: &str = "deck.custom_slide_sizes";

/// How tall every user slide size is, in slide pixels.
const HEIGHT: u32 = 1080;

/// The widest and the tallest a slide may be: 4 to 1.
const MOST_STRETCH: f64 = 4.0;

/// How a new ratio is given in its dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioSource {
    /// Two numbers, as in 16:9.
    Ratio,
    /// A width and height in pixels.
    Resolution,
    /// An added display or output, by its place in the dialog's menu.
    Output(usize),
}

impl Controller {
    /// Every slide size the Aspect ratio menus offer, with its name: the
    /// presets, then the user's own.
    pub(crate) fn slide_sizes(&self) -> Vec<(String, SlideSize)> {
        let mut sizes: Vec<(String, SlideSize)> = SlideSize::PRESETS
            .iter()
            .map(|(name, size)| (name.to_string(), *size))
            .collect();
        sizes.extend(
            self.custom_slide_sizes()
                .into_iter()
                .map(|size| (ratio_name(size), size)),
        );
        sizes
    }

    /// Where `size` is in the Aspect ratio menus, or -1 (blank).
    pub(crate) fn slide_size_index(&self, size: SlideSize) -> i32 {
        index_of(&self.slide_sizes(), size)
    }

    /// The size at `index` in the Aspect ratio menus.
    pub(crate) fn listed_slide_size(&self, index: usize) -> Option<SlideSize> {
        self.slide_sizes().get(index).map(|(_, size)| *size)
    }

    fn custom_slide_sizes(&self) -> Vec<SlideSize> {
        self.database()
            .and_then(|database| database.setting(SETTING).ok().flatten())
            .map(|saved| sizes_from_setting(&saved))
            .unwrap_or_default()
    }

    /// The Create New Ratio dialog's Create: adds the size and closes it,
    /// or says in the dialog what is wrong.
    pub fn create_slide_size(&mut self, source: RatioSource, first: &str, second: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let measured = match source {
            RatioSource::Ratio | RatioSource::Resolution => {
                (typed_number(first), typed_number(second))
            }
            RatioSource::Output(index) => self
                .measured_outputs()
                .get(index)
                .map(|output| {
                    (
                        Some(f64::from(output.width)),
                        Some(f64::from(output.height)),
                    )
                })
                .unwrap_or_default(),
        };
        let added = match measured {
            (Some(width), Some(height)) => scaled_size(width, height)
                .ok_or_else(|| format!("At most {}:1 either way", MOST_STRETCH as u32)),
            _ => Err("Type two numbers above 0".to_string()),
        }
        .and_then(|size| {
            match self
                .slide_sizes()
                .into_iter()
                .find(|(_, listed)| *listed == size)
            {
                Some((existing, _)) => Err(format!("Same as {existing}")),
                None => Ok(size),
            }
        });
        let slide_sizes = ui.global::<ui::SlideSizes>();
        match added {
            Ok(size) => {
                let mut sizes = self.custom_slide_sizes();
                sizes.push(size);
                self.save_setting(SETTING, &sizes_to_setting(&sizes));
                slide_sizes.set_dialog_open(false);
                self.highlight_display("");
                self.slide_sizes_changed();
            }
            Err(problem) => slide_sizes.set_dialog_error(problem.into()),
        }
    }

    /// The dialog's Output list points at output `index` (-1: none): it
    /// is ringed in red on its display (ADR-0003).
    pub fn highlight_ratio_output(&self, index: i32) {
        let label = usize::try_from(index)
            .ok()
            .and_then(|index| self.measured_outputs().into_iter().nth(index))
            .map(|output| output.label)
            .unwrap_or_default();
        self.highlight_display(&label);
    }

    /// A user slide size's bin (its place among the user's own).
    pub fn delete_slide_size(&mut self, index: usize) {
        let mut sizes = self.custom_slide_sizes();
        if index >= sizes.len() {
            return;
        }
        sizes.remove(index);
        self.save_setting(SETTING, &sizes_to_setting(&sizes));
        self.slide_sizes_changed();
    }

    /// The added outputs whose size is known, as the dialog's menu lists
    /// them.
    fn measured_outputs(&self) -> Vec<protocol::DisplayInfo> {
        self.added_outputs()
            .into_iter()
            .filter(|output| output.width > 0 && output.height > 0)
            .collect()
    }

    /// The user's sizes changed: fills the menus, and shows each one's
    /// choice again (a deleted size moves the ones after it).
    fn slide_sizes_changed(&mut self) {
        self.show_slide_sizes();
        self.show_deck_defaults();
        self.show_editor_deck();
        self.show_current_design();
    }

    /// Fills every Aspect ratio menu, the user's list and the dialog's
    /// menu of the added displays and outputs.
    pub(crate) fn show_slide_sizes(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let strings = |items: Vec<String>| -> ModelRc<SharedString> {
            ModelRc::new(VecModel::from(
                items
                    .into_iter()
                    .map(SharedString::from)
                    .collect::<Vec<_>>(),
            ))
        };
        let slide_sizes = ui.global::<ui::SlideSizes>();
        slide_sizes.set_names(strings(
            self.slide_sizes()
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        ));
        let rows: Vec<ui::CustomSize> = self
            .custom_slide_sizes()
            .into_iter()
            .map(|size| ui::CustomSize {
                name: ratio_name(size).into(),
                details: format!("{}×{}", size.width, size.height).into(),
            })
            .collect();
        slide_sizes.set_custom(ModelRc::new(VecModel::from(rows)));
        let outputs: Vec<String> = self
            .measured_outputs()
            .iter()
            .map(|output| {
                format!(
                    "{} ({}×{})",
                    self.display_name(&output.label),
                    output.width,
                    output.height
                )
            })
            .collect();
        slide_sizes.set_displays(strings(outputs));
    }
}

/// Where `size` is in `sizes`, or -1.
fn index_of(sizes: &[(String, SlideSize)], size: SlideSize) -> i32 {
    sizes
        .iter()
        .position(|(_, listed)| *listed == size)
        .map_or(-1, |index| index as i32)
}

/// A number typed in the dialog ("16", "2.35", "2,35"); `None` if it
/// isn't one.
fn typed_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

/// A slide size of shape `width` to `height`, [`HEIGHT`] tall. `None` if
/// either isn't a positive number or it is stretched past 4 to 1.
fn scaled_size(width: f64, height: f64) -> Option<SlideSize> {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return None;
    }
    let stretch = width / height;
    if !(1.0 / MOST_STRETCH..=MOST_STRETCH).contains(&stretch) {
        return None;
    }
    Some(SlideSize {
        width: (f64::from(HEIGHT) * stretch).round() as u32,
        height: HEIGHT,
    })
}

/// A user size's name: its shape to one, to two decimals ("2:1",
/// "2.35:1", "0.56:1").
fn ratio_name(size: SlideSize) -> String {
    let ratio = f64::from(size.width) / f64::from(size.height.max(1));
    let text = format!("{ratio:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text}:1")
}

/// The user's slide sizes as saved: "2160x1080" per line.
fn sizes_to_setting(sizes: &[SlideSize]) -> String {
    sizes
        .iter()
        .map(|size| format!("{}x{}", size.width, size.height))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The user's slide sizes from [`sizes_to_setting`]; lines that aren't
/// one are left out.
fn sizes_from_setting(text: &str) -> Vec<SlideSize> {
    text.lines()
        .filter_map(|line| {
            let (width, height) = line.split_once('x')?;
            let size = SlideSize {
                width: width.parse().ok()?,
                height: height.parse().ok()?,
            };
            (size.width > 0 && size.height > 0).then_some(size)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/slide_sizes.rs"]
mod tests;
