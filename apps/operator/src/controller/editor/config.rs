//! The Config section at the bottom of every element's sections: its
//! class (ADR-0014), what a text box shows (ADR-0010), a screen's live
//! input kind and a theme box's imported text.

use crate::controller::Controller;
use crate::controller::editor::colors::show_color;
use crate::ui::{AppWindow, ElementConfig};
use model::{Clock, Element, TextSource};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

/// The world's time zones by name, and the computer's (if it has a name),
/// listed once on a background thread the first time a text box shows
/// the time.
pub(crate) struct TimeZones {
    pub(crate) computer: Option<String>,
    pub(crate) names: Vec<String>,
}

impl Controller {
    /// Shows the Config section for the selection: only with one element.
    pub(crate) fn show_config(&self, ui: &AppWindow, selected: &[(usize, &Element)]) {
        let config = ui.global::<ElementConfig>();
        let single = match selected {
            [(_, element)] => Some(*element),
            _ => None,
        };
        config.set_shown(single.is_some());
        config
            .set_on_screen(single.is_some() && self.editor.overlays_mode && self.editing_screen());
        // A theme's text box: whether it receives imported text.
        let import_box = match single {
            Some(Element::Text(text_box)) if self.editor.overlays_mode && self.editing_theme() => {
                Some(text_box.import_lines)
            }
            _ => None,
        };
        config.set_import_shown(import_box.is_some());
        if let Some(lines) = import_box {
            config.set_import_box(lines.is_some());
            config.set_import_lines_text(
                lines
                    .map(|lines| lines.to_string())
                    .unwrap_or_default()
                    .into(),
            );
        }
        let Some(element) = single else {
            return;
        };
        config.set_class(element.class().into());
        let source = match element {
            Element::Text(text_box) => Some(text_box.text_source.as_ref()),
            _ => None,
        };
        config.set_source_shown(source.is_some());
        let source = source.flatten();
        config.set_source(match source {
            None => 0,
            Some(TextSource::CurrentSlide) => 1,
            Some(TextSource::PreviousSlide) => 2,
            Some(TextSource::NextSlide) => 3,
            Some(TextSource::Timer { .. }) => 4,
            Some(TextSource::CurrentTime(_)) => 5,
            Some(TextSource::SongInfo) => 6,
        });
        match source {
            Some(TextSource::Timer {
                timer,
                overtime_color,
            }) => {
                let timers = self.quick_timers.list.as_deref().unwrap_or_default();
                let mut names: Vec<slint::SharedString> = timers
                    .iter()
                    .map(|listed| listed.timer.name.as_str().into())
                    .collect();
                if names.is_empty() {
                    names.push("No timers yet".into());
                }
                config.set_timers(ModelRc::new(VecModel::from(names)));
                let chosen = timers.iter().position(|listed| Some(listed.id) == *timer);
                config.set_timer(chosen.map_or(-1, |index| index as i32));
                // Only a timer that keeps counting goes past zero.
                config.set_overtime_shown(
                    chosen.is_some_and(|index| timers[index].timer.keep_counting),
                );
                config.set_overtime_on(overtime_color.is_some());
                show_color(*overtime_color, |color, hex| {
                    config.set_overtime_color(color);
                    config.set_overtime_hex(hex);
                });
            }
            Some(TextSource::CurrentTime(clock)) => self.show_clock(&config, clock),
            _ => {}
        }
    }

    /// The time's zone, format and seconds. The zones are listed the first
    /// time they are needed, off the window's thread.
    fn show_clock(&self, config: &ElementConfig<'_>, clock: &Clock) {
        let zones = self.editor.time_zones.as_ref();
        let computer = match zones.and_then(|zones| zones.computer.as_deref()) {
            Some(name) => format!("Computer ({name})"),
            None => "Computer".to_string(),
        };
        let mut names: Vec<slint::SharedString> = vec![computer.into()];
        let zone = match (zones, &clock.zone) {
            (_, None) => 0,
            (Some(zones), Some(name)) => zones
                .names
                .iter()
                .position(|known| known == name)
                .map_or(0, |index| index as i32 + 1),
            // Still being listed: the chosen one shows meanwhile.
            (None, Some(name)) => {
                names.push(name.as_str().into());
                1
            }
        };
        match zones {
            Some(zones) => names.extend(zones.names.iter().map(|name| name.as_str().into())),
            None => self.list_time_zones(),
        }
        config.set_zone_matches(ModelRc::new(VecModel::from(zone_matches(
            &names,
            &self.editor.zone_query,
        ))));
        config.set_zones(ModelRc::new(VecModel::from(names)));
        config.set_zone(zone);
        config.set_hours(i32::from(clock.twenty_four_hours));
        config.set_seconds(clock.seconds);
    }

    /// Typing in the time zone search box.
    pub fn editor_search_zones(&mut self, query: &str) {
        query.trim().clone_into(&mut self.editor.zone_query);
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let config = ui.global::<ElementConfig>();
        let names: Vec<slint::SharedString> = config.get_zones().iter().collect();
        config.set_zone_matches(ModelRc::new(VecModel::from(zone_matches(
            &names,
            &self.editor.zone_query,
        ))));
    }

    /// Lists the world's time zones on a background thread (it reads the
    /// system's zone files), once.
    fn list_time_zones(&self) {
        if self.editor.listing_time_zones.replace(true) {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("time-zones".into())
            .spawn(|| {
                let computer = jiff::tz::TimeZone::system().iana_name().map(String::from);
                let mut names: Vec<String> = jiff::tz::db()
                    .available()
                    .map(|name| name.to_string())
                    .collect();
                names.sort();
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.editor.time_zones = Some(TimeZones { computer, names });
                        controller.show_editor_toolbar();
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't list the time zones");
        }
    }
}

/// The places in `names` of the zones matching `query`: every word in it,
/// in any case, with "New York" finding "America/New_York".
fn zone_matches(names: &[slint::SharedString], query: &str) -> Vec<i32> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect();
    names
        .iter()
        .enumerate()
        .filter(|(_, name)| {
            let name = name.to_lowercase().replace('_', " ");
            words.iter().all(|word| name.contains(word.as_str()))
        })
        .map(|(place, _)| place as i32)
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/config.rs"]
mod tests;
