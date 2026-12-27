//! The small window that makes or changes a timer: its name, whether it
//! counts down a length or to a time of day, and whether it counts past
//! zero.

use super::ListedTimer;
use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui::QuickTimers;
use macros::timers::times::{parse_length, time_text};
use model::{Timer, TimerCount};
use slint::ComponentHandle;

/// What the window's fields hold.
pub(crate) struct Form {
    pub(crate) name: String,
    /// 0: for a length; 1: until a time of day.
    pub(crate) kind: i32,
    pub(crate) length: String,
    pub(crate) clock: String,
    pub(crate) pm: bool,
    pub(crate) keep_counting: bool,
}

/// The timer the form describes, or what to fix, in a few words.
pub(crate) fn read_form(form: &Form) -> Result<Timer, &'static str> {
    let name = form.name.trim();
    if name.is_empty() {
        return Err("Give it a name.");
    }
    let counts = if form.kind == 0 {
        let millis = parse_length(&form.length)
            .filter(|millis| *millis >= 1000)
            .ok_or("Type a length, such as 5:00.")?;
        let seconds = u32::try_from(millis / 1000).map_err(|_| "That's too long.")?;
        TimerCount::Length { seconds }
    } else {
        let (hour, minute) =
            parse_clock(&form.clock, form.pm).ok_or("Type a time, such as 10:30.")?;
        TimerCount::UntilTime { hour, minute }
    };
    Ok(Timer {
        name: name.to_string(),
        counts,
        keep_counting: form.keep_counting,
    })
}

/// Whether `name` is already another timer's: names are compared without
/// the spaces around them or capitals, so each timer reads differently
/// in menus and macros.
pub(crate) fn name_taken<'a>(name: &str, others: impl IntoIterator<Item = &'a str>) -> bool {
    let name = name.trim().to_lowercase();
    others
        .into_iter()
        .any(|other| other.trim().to_lowercase() == name)
}

/// "10:30" or "10" on a 12-hour clock, with AM or PM, as hour (0 to 23)
/// and minute.
fn parse_clock(text: &str, pm: bool) -> Option<(u8, u8)> {
    let (hour, minute) = match text.trim().split_once(':') {
        Some((hour, minute)) => (hour.trim(), minute.trim()),
        None => (text.trim(), "0"),
    };
    let hour: u8 = hour.parse().ok().filter(|hour| (1..=12).contains(hour))?;
    let minute: u8 = minute.parse().ok().filter(|minute| *minute < 60)?;
    Some((hour % 12 + if pm { 12 } else { 0 }, minute))
}

/// The form showing `timer`.
fn form_of(timer: &Timer) -> Form {
    let (kind, length, clock, pm) = match timer.counts {
        TimerCount::Length { seconds } => (
            0,
            time_text(i64::from(seconds) * 1000),
            String::new(),
            false,
        ),
        TimerCount::UntilTime { hour, minute } => {
            let shown = match hour % 12 {
                0 => 12,
                other => other,
            };
            (
                1,
                "5:00".to_string(),
                format!("{shown}:{minute:02}"),
                hour >= 12,
            )
        }
    };
    Form {
        name: timer.name.clone(),
        kind,
        length,
        clock,
        pm,
        keep_counting: timer.keep_counting,
    }
}

impl Controller {
    /// The + under the list: the window, for a new timer.
    pub fn timers_add(&mut self) {
        // A mirror can't make, change or delete timers (ADR-0024).
        if self.is_mirror() {
            return;
        }
        self.quick_timers.editing = None;
        // A name no timer has yet: "Timer", else "Timer [1]" and so on.
        let names: Vec<String> = self
            .listed_timers()
            .iter()
            .map(|listed| listed.timer.name.clone())
            .collect();
        let taken = |name: &str| name_taken(name, names.iter().map(String::as_str));
        let name = if taken("Timer") {
            model::duplicate_title("Timer", taken)
        } else {
            "Timer".to_string()
        };
        self.open_timer_dialog(
            "New Timer",
            "Create",
            &form_of(&Timer {
                name,
                ..Timer::default()
            }),
        );
    }

    /// Right-click → Edit…: the window, for timer `index`.
    pub fn timers_edit(&mut self, index: usize) {
        // A mirror can't make, change or delete timers (ADR-0024).
        if self.is_mirror() {
            return;
        }
        let Some(listed) = self
            .quick_timers
            .list
            .as_ref()
            .and_then(|list| list.get(index))
        else {
            return;
        };
        let form = form_of(&listed.timer);
        self.quick_timers.editing = Some(listed.id);
        self.open_timer_dialog("Edit Timer", "Done", &form);
    }

    fn open_timer_dialog(&self, title: &str, button: &str, form: &Form) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let timers = ui.global::<QuickTimers>();
        timers.set_dialog_title(title.into());
        timers.set_dialog_button(button.into());
        timers.set_dialog_name(form.name.as_str().into());
        timers.set_dialog_kind(form.kind);
        timers.set_dialog_length(form.length.as_str().into());
        timers.set_dialog_clock(form.clock.as_str().into());
        timers.set_dialog_pm(form.pm);
        timers.set_dialog_keep_counting(form.keep_counting);
        timers.set_dialog_problem("".into());
        timers.set_dialog_open(true);
    }

    /// Create / Done in the window: keeps the timer, reset, or says what
    /// to fix.
    pub fn timers_dialog_done(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let window = ui.global::<QuickTimers>();
        let form = Form {
            name: window.get_dialog_name().into(),
            kind: window.get_dialog_kind(),
            length: window.get_dialog_length().into(),
            clock: window.get_dialog_clock().into(),
            pm: window.get_dialog_pm(),
            keep_counting: window.get_dialog_keep_counting(),
        };
        let timer = match read_form(&form) {
            Ok(timer) => timer,
            Err(problem) => {
                window.set_dialog_problem(problem.into());
                return;
            }
        };
        let editing = self.quick_timers.editing;
        let others: Vec<String> = self
            .listed_timers()
            .iter()
            .filter(|listed| Some(listed.id) != editing)
            .map(|listed| listed.timer.name.clone())
            .collect();
        if name_taken(&timer.name, others.iter().map(String::as_str)) {
            window.set_dialog_problem("Another timer has that name.".into());
            return;
        }
        window.set_dialog_open(false);
        let Some(database) = self.database() else {
            return;
        };
        let kept = match self.quick_timers.editing {
            Some(id) => database.save_timer(id, &timer).map(|()| id),
            None => database.add_timer(&timer),
        };
        let id = match kept {
            Ok(id) => id,
            Err(error) => {
                show_error("Couldn't keep the timer", &error.to_string());
                return;
            }
        };
        let list = self.listed_timers();
        let listed = ListedTimer::new(id, timer);
        match list.iter_mut().find(|listed| listed.id == id) {
            Some(existing) => *existing = listed,
            None => list.push(listed),
        }
        self.show_timers(true);
    }

    /// Cancel in the window.
    pub fn timers_dialog_cancel(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<QuickTimers>().set_dialog_open(false);
        }
    }

    /// Right-click → Delete: the timer goes.
    pub fn timers_delete(&mut self, index: usize) {
        // A mirror can't make, change or delete timers (ADR-0024).
        if self.is_mirror() {
            return;
        }
        let Some(id) = self
            .quick_timers
            .list
            .as_ref()
            .and_then(|list| list.get(index))
            .map(|listed| listed.id)
        else {
            return;
        };
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.delete_timer(id) {
            show_error("Couldn't delete the timer", &error.to_string());
            return;
        }
        if let Some(list) = self.quick_timers.list.as_mut() {
            list.retain(|listed| listed.id != id);
        }
        self.show_timers(true);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/quick_timers/dialog.rs"]
mod tests;
