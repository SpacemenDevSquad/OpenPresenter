//! The slide sizes every Aspect ratio menu offers (ADR-0005): the presets,
//! then the user's own from Settings → Deck, made from a typed ratio
//! ("16:8"), a typed resolution ("1920x1080"), or a display's or output's
//! resolution, copied once.
//!
//! They are kept in the operator's settings, one per line. Like the
//! presets, each is 1080 slide pixels tall, so font sizes mean the same
//! whatever the shape. Deleting one changes no deck: a deck keeps its
//! size, and the menus show it blank.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use model::SlideSize;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

/// Settings key of the user's slide sizes: one per line, as
/// "2160x1080 16:8" (the size, then its name).
const SETTING: &str = "deck.custom_slide_sizes";

/// How tall every user slide size is, in slide pixels.
const HEIGHT: u32 = 1080;

/// The widest and the tallest a slide may be: 4 to 1.
const MOST_STRETCH: f64 = 4.0;

impl Controller {
    /// Every slide size the Aspect ratio menus offer, with its name: the
    /// presets, then the user's own.
    pub(crate) fn slide_sizes(&self) -> Vec<(String, SlideSize)> {
        let mut sizes: Vec<(String, SlideSize)> = SlideSize::PRESETS
            .iter()
            .map(|(name, size)| (name.to_string(), *size))
            .collect();
        sizes.extend(self.custom_slide_sizes());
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

    fn custom_slide_sizes(&self) -> Vec<(String, SlideSize)> {
        self.database()
            .and_then(|database| database.setting(SETTING).ok().flatten())
            .map(|saved| sizes_from_setting(&saved))
            .unwrap_or_default()
    }

    /// Settings → Deck's Add: a typed ratio or resolution.
    pub fn add_typed_slide_size(&mut self, text: &str) {
        match typed_size(text) {
            Some((name, size)) => self.add_slide_size(name, size),
            None => show_error(
                "Couldn't add the aspect ratio",
                "Type a ratio like 16:9 or a resolution like 1920x1080.",
            ),
        }
    }

    /// Settings → Deck's From display: the shape of output `index` in its
    /// menu, copied now.
    pub fn add_display_slide_size(&mut self, index: usize) {
        let Some(output) = self.measured_outputs().into_iter().nth(index) else {
            return;
        };
        let name = format!(
            "{} ({}×{})",
            self.display_name(&output.label),
            output.width,
            output.height
        );
        match scaled_size(f64::from(output.width), f64::from(output.height)) {
            Some(size) => self.add_slide_size(name, size),
            None => show_error(
                "Couldn't add the aspect ratio",
                "That display is too narrow.",
            ),
        }
    }

    fn add_slide_size(&mut self, name: String, size: SlideSize) {
        if let Some((existing, _)) = self
            .slide_sizes()
            .into_iter()
            .find(|(_, listed)| *listed == size)
        {
            show_error(
                "Couldn't add the aspect ratio",
                &format!("It's the same shape as {existing}."),
            );
            return;
        }
        let mut sizes = self.custom_slide_sizes();
        sizes.push((name, size));
        self.save_setting(SETTING, &sizes_to_setting(&sizes));
        self.slide_sizes_changed();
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

    /// The added outputs whose size is known, as the From display menu
    /// lists them.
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

    /// Fills every Aspect ratio menu, the user's list and the From display
    /// menu (with the added displays and outputs).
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
            .map(|(name, size)| ui::CustomSize {
                name: name.into(),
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

/// A typed ratio ("16:8") or resolution ("1920x1080", "1920 × 1080"): its
/// name and slide size. `None` if it is neither, or stretched past 4 to 1.
fn typed_size(text: &str) -> Option<(String, SlideSize)> {
    let text = text.trim();
    let (separator, shown) = if text.contains(':') {
        (':', ":")
    } else {
        (if text.contains('×') { '×' } else { 'x' }, "×")
    };
    let (width, height) = text
        .to_lowercase()
        .split_once(separator)
        .map(|(width, height)| {
            (
                width.trim().parse::<f64>().ok(),
                height.trim().parse::<f64>().ok(),
            )
        })?;
    let (width, height) = (width?, height?);
    let size = scaled_size(width, height)?;
    Some((format!("{}{shown}{}", number(width), number(height)), size))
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

/// `value` as typed, without a needless ".0".
fn number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

/// The user's slide sizes as saved: "2160x1080 16:8" per line.
fn sizes_to_setting(sizes: &[(String, SlideSize)]) -> String {
    sizes
        .iter()
        .map(|(name, size)| format!("{}x{} {name}", size.width, size.height))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The user's slide sizes from [`sizes_to_setting`]; lines that aren't
/// one are left out.
fn sizes_from_setting(text: &str) -> Vec<(String, SlideSize)> {
    text.lines()
        .filter_map(|line| {
            let (size, name) = line.split_once(' ')?;
            let (width, height) = size.split_once('x')?;
            let size = SlideSize {
                width: width.parse().ok()?,
                height: height.parse().ok()?,
            };
            (size.width > 0 && size.height > 0 && !name.is_empty())
                .then(|| (name.to_string(), size))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/slide_sizes.rs"]
mod tests;
