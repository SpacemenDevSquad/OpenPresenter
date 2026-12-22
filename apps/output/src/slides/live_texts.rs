//! Text boxes showing a timer or the time of day (ADR-0010). The operator
//! sends what the timers show (ADR-0014); the time of day comes from this
//! computer's clock, so it needs no messages.

use model::{Clock, Element, Slide, TextSource};

/// What the library's timers show now, as last sent.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LiveTexts {
    timers: Vec<protocol::TimerText>,
}

impl LiveTexts {
    /// The timers' texts the operator sent. Returns true if any changed.
    pub fn set_timers(&mut self, timers: Vec<protocol::TimerText>) -> bool {
        if self.timers == timers {
            return false;
        }
        self.timers = timers;
        true
    }

    /// `slide` as it shows at `now`: each text box showing a timer or the
    /// time shows it in its own style (a timer past zero in its overtime
    /// color, if it has one), and no longer has a source. `None` if it has
    /// no such boxes.
    pub fn apply_to(&self, slide: &Slide, now: jiff::Timestamp) -> Option<Slide> {
        let live = |element: &Element| {
            matches!(
                element,
                Element::Text(text_box) if matches!(
                    text_box.text_source,
                    Some(TextSource::Timer { .. } | TextSource::CurrentTime(_))
                )
            )
        };
        if !slide.elements.iter().any(live) {
            return None;
        }
        let mut shown = slide.clone();
        for element in &mut shown.elements {
            let Element::Text(text_box) = element else {
                continue;
            };
            let (text, color) = match &text_box.text_source {
                Some(TextSource::Timer {
                    timer,
                    overtime_color,
                }) => {
                    let found = self.timers.iter().find(|known| Some(known.timer) == *timer);
                    let color =
                        overtime_color.filter(|_| found.is_some_and(|found| found.overtime));
                    (
                        found.map(|found| found.text.clone()).unwrap_or_default(),
                        color,
                    )
                }
                Some(TextSource::CurrentTime(clock)) => (clock_text(clock, now), None),
                _ => continue,
            };
            text_box.text_source = None;
            text_box.spans.clear();
            text_box.text = text;
            if let Some(color) = color {
                text_box.style.color = color;
            }
        }
        Some(shown)
    }
}

/// Whether `slide` has a text box showing the time of day, which changes
/// by itself.
pub fn shows_clock(slide: &Slide) -> bool {
    slide
        .text_boxes()
        .any(|text_box| matches!(text_box.text_source, Some(TextSource::CurrentTime(_))))
}

/// The time of day at `now` as `clock` shows it, such as "2:05 PM" or
/// "14:05:09". A zone this computer doesn't know shows its own time.
pub fn clock_text(clock: &Clock, now: jiff::Timestamp) -> String {
    let zone = clock
        .zone
        .as_deref()
        .and_then(|name| jiff::tz::db().get(name).ok())
        .unwrap_or_else(jiff::tz::TimeZone::system);
    let format = match (clock.twenty_four_hours, clock.seconds) {
        (false, false) => "%-I:%M %p",
        (false, true) => "%-I:%M:%S %p",
        (true, false) => "%H:%M",
        (true, true) => "%H:%M:%S",
    };
    now.to_zoned_datetime(zone).strftime(format).to_string()
}

#[cfg(test)]
#[path = "../../tests/unit/slides/live_texts.rs"]
mod tests;
