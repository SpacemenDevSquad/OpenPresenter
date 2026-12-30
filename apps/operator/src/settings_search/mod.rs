//! The search bar of Settings: finds a setting by name and goes to it,
//! scrolled into view and highlighted for a moment.

pub(crate) mod entries;

use crate::ui::{AppWindow, Navigation, SettingFound, SettingsSearch};
use entries::{Entry, Page, entries};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use std::time::Duration;

/// The most results shown.
const MOST_RESULTS: usize = 12;
/// How long after the jump the setting is scrolled into view: the page,
/// if it was another, is laid out by then.
const REVEAL_DELAY: Duration = Duration::from_millis(40);
/// How long a setting gone to stays highlighted.
const HIGHLIGHT: Duration = Duration::from_millis(1800);

/// The settings `query` finds, best first: every word in it is in the
/// name or the place, and names that start with it come first.
pub(crate) fn matches(query: &str) -> Vec<Entry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<(u8, Entry)> = entries()
        .into_iter()
        .filter_map(|entry| {
            let name = entry.name.to_lowercase();
            let all = format!("{name} {}", entry.place().to_lowercase());
            if !words.iter().all(|word| all.contains(word)) {
                return None;
            }
            let rank = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else if words.iter().all(|word| name.contains(word)) {
                2
            } else {
                3
            };
            Some((rank, entry))
        })
        .collect();
    // A stable sort keeps the pages' own order within a rank.
    found.sort_by_key(|(rank, _)| *rank);
    found
        .into_iter()
        .take(MOST_RESULTS)
        .map(|(_, entry)| entry)
        .collect()
}

/// Shows what `query` finds under the search bar.
pub(crate) fn show_results(ui: &AppWindow, query: &str) {
    let rows: Vec<SettingFound> = matches(query)
        .iter()
        .map(|entry| SettingFound {
            name: entry.name.as_str().into(),
            place: entry.place().into(),
        })
        .collect();
    ui.global::<SettingsSearch>()
        .set_results(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Goes to result `index` of `query`: its page, scrolled to the setting,
/// highlighted for a moment.
pub(crate) fn go_to(ui: &AppWindow, query: &str, index: i32) {
    let Some(entry) = usize::try_from(index)
        .ok()
        .and_then(|index| matches(query).into_iter().nth(index))
    else {
        return;
    };
    // The page, scrolled to the section if it opens now; no jump on a page
    // already open, so its scrolling and the setting's can't race.
    let navigation = ui.global::<Navigation>();
    navigation.set_settings_section(i32::try_from(entry.section).unwrap_or(0));
    navigation.set_settings_page(match entry.page {
        Page::Configuration => 1,
        Page::Connections => 0,
        Page::Hotkeys => 2,
    });
    let search = ui.global::<SettingsSearch>();
    let id: slint::SharedString = entry.id.into();
    search.set_found(id.clone());
    let weak = ui.as_weak();
    slint::Timer::single_shot(REVEAL_DELAY, move || {
        if let Some(ui) = weak.upgrade() {
            let search = ui.global::<SettingsSearch>();
            search.set_reveal(search.get_reveal() + 1);
        }
    });
    let weak = ui.as_weak();
    slint::Timer::single_shot(HIGHLIGHT, move || {
        if let Some(ui) = weak.upgrade() {
            let search = ui.global::<SettingsSearch>();
            // Unless another was gone to meanwhile.
            if search.get_found() == id {
                search.set_found("".into());
            }
        }
    });
}

#[cfg(test)]
#[path = "../../tests/unit/settings_search.rs"]
mod tests;
