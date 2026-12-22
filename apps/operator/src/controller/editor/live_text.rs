//! A text box showing a timer or the time (ADR-0010): which timer, its
//! overtime color, and the time's zone, format and seconds.

use crate::controller::Controller;
use crate::controller::quick_timers::counting;
use model::{Clock, Color, Element, TextSource};
use std::time::SystemTime;

/// An overtime color's first value: red.
const OVERTIME_RED: Color = Color::rgba(255, 59, 48, 255);

impl Controller {
    /// The Config section's Timer menu: the library's timer at `index`.
    pub fn editor_set_source_timer(&mut self, index: i32) {
        let Some(id) = usize::try_from(index)
            .ok()
            .and_then(|index| self.listed_timers().get(index))
            .map(|listed| listed.id)
        else {
            return;
        };
        self.change_source(|source| match source {
            TextSource::Timer { timer, .. } => timer.replace(id) != Some(id),
            _ => false,
        });
    }

    /// The Overtime color box: past zero, the text turns a color (red
    /// first), or keeps its own.
    pub fn editor_set_overtime_on(&mut self, on: bool) {
        self.change_source(|source| match source {
            TextSource::Timer { overtime_color, .. } if overtime_color.is_some() != on => {
                *overtime_color = on.then_some(OVERTIME_RED);
                true
            }
            _ => false,
        });
    }

    /// The overtime color was picked or typed.
    pub(crate) fn editor_set_overtime_color(&mut self, color: Color) {
        self.change_source(|source| match source {
            TextSource::Timer { overtime_color, .. } => {
                overtime_color.replace(color) != Some(color)
            }
            _ => false,
        });
    }

    /// The Time zone menu: 0 the computer's, then the listed zones.
    pub fn editor_set_time_zone(&mut self, index: i32) {
        let zone = match usize::checked_sub(index.max(0) as usize, 1) {
            None => None,
            Some(place) => match self.editor.time_zones.as_ref() {
                Some(zones) => zones.names.get(place).cloned(),
                // Not listed yet: only the zone already chosen is shown.
                None => return,
            },
        };
        self.change_clock(|clock| {
            let changed = clock.zone != zone;
            clock.zone = zone;
            changed
        });
    }

    /// The Format menu: 0 AM/PM, 1 24HR.
    pub fn editor_set_clock_hours(&mut self, index: i32) {
        let twenty_four_hours = index == 1;
        self.change_clock(|clock| {
            let changed = clock.twenty_four_hours != twenty_four_hours;
            clock.twenty_four_hours = twenty_four_hours;
            changed
        });
    }

    /// The Show seconds box.
    pub fn editor_set_clock_seconds(&mut self, seconds: bool) {
        self.change_clock(|clock| {
            let changed = clock.seconds != seconds;
            clock.seconds = seconds;
            changed
        });
    }

    fn change_clock(&mut self, change: impl FnOnce(&mut Clock) -> bool) {
        self.change_source(|source| match source {
            TextSource::CurrentTime(clock) => change(clock),
            _ => false,
        });
    }

    /// Changes the one selected text box's source with `change` (which
    /// says whether it changed anything), and its stand-in text with it.
    fn change_source(&mut self, change: impl FnOnce(&mut TextSource) -> bool) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        self.end_typing();
        let changed = match self.editor_element_mut(index) {
            Some(Element::Text(text_box)) => text_box.text_source.as_mut().is_some_and(change),
            _ => false,
        };
        if changed {
            self.refresh_stand_in(index);
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// Text box `index` shows what its source would, as near as the editor
    /// knows: a timer's time now, or a stand-in such as "Next slide".
    pub(crate) fn refresh_stand_in(&mut self, index: usize) {
        let source = match self.editor_element_mut(index) {
            Some(Element::Text(text_box)) => text_box.text_source.clone(),
            _ => None,
        };
        let Some(source) = source else {
            return;
        };
        let text = match &source {
            TextSource::Timer {
                timer: Some(id), ..
            } => self
                .quick_timers
                .list
                .iter()
                .flatten()
                .find(|listed| listed.id == *id)
                .map(|listed| counting::shown_time(&listed.timer, listed.state, SystemTime::now()))
                .unwrap_or_else(|| source.placeholder()),
            _ => source.placeholder(),
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            text_box.text = text;
            text_box.spans.clear();
        }
    }
}
