//! What signed-in Controllers see of OpenPresenter: whether Previous and
//! Next can go anywhere, and the quick menu's pinned macros, props and
//! timers. The operator sets it; every Controller gets all of it once, then
//! only the parts that changed.

use super::messages::{Reply, TimerReply};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

/// Everything a Controller shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Controls {
    /// Which slide buttons do anything.
    pub slides: SlideButtons,
    /// The live slide.
    pub live: LiveSlide,
    /// The pinned macros, in order.
    pub macros: Vec<MacroButton>,
    /// The props, in order.
    pub props: Vec<PropButton>,
    /// The timers, in order.
    pub timers: Vec<TimerRow>,
}

/// Which slide buttons do anything.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct SlideButtons {
    /// There is a slide before the live one to go to.
    pub previous: bool,
    /// There is a slide after the live one, or none is live and there is a
    /// first one.
    pub next: bool,
}

/// Which slide is live: its number in running order in the playlist
/// named `playlist` ([`Playlist::id`](super::playlist::Playlist::id)).
/// Remotes ask to move from it, so a request that comes after someone else
/// moved changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiveSlide {
    /// The open playlist; `None` when none is open.
    #[serde(default)]
    pub playlist: Option<String>,
    /// The live slide; `None` when none is.
    #[serde(default)]
    pub slide: Option<usize>,
}

/// A pinned macro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MacroButton {
    /// The library's id for it.
    pub id: i64,
    /// What it is called.
    pub name: String,
    /// Its symbol, as the web remote names it: "play", "star"…
    pub symbol: String,
    /// A run from a button is going: it can't be started again till then.
    pub running: bool,
}

/// A prop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PropButton {
    /// The library's id for it.
    pub id: i64,
    /// What it is called.
    pub name: String,
    /// It is on screen.
    pub on: bool,
}

/// A timer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerRow {
    /// The library's id for it.
    pub id: i64,
    /// What it is called.
    pub name: String,
    /// Where it is.
    pub time: TimerTime,
    /// It goes on counting below zero instead of stopping there.
    pub keeps_counting: bool,
}

/// Where a timer is. Running timers are sent once, with the time left when
/// sent, and the device counts down by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerTime {
    /// Counting to a time of day that it hasn't started for: it shows the
    /// time ("10:30 AM").
    Until(String),
    /// Stopped with this many milliseconds left (negative: overtime).
    Held(i64),
    /// Counting: zero is at this moment.
    Running(SystemTime),
}

/// A prop's picture, as a JPEG in base64, made once for every Controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    /// Goes up with every new picture, to send each only once.
    pub(crate) number: u64,
    pub(crate) jpeg: Arc<str>,
}

/// The controls and the props' pictures, which connections watch.
#[derive(Debug, Clone, Default)]
pub(crate) struct ControlState {
    pub(crate) controls: Controls,
    /// By prop id.
    pub(crate) pictures: HashMap<i64, Picture>,
}

/// What one Controller was last sent.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    slides: Option<SlideButtons>,
    live: Option<LiveSlide>,
    macros: Option<Vec<MacroButton>>,
    props: Option<Vec<PropButton>>,
    timers: Option<Vec<TimerRow>>,
    /// The number of the picture sent, by prop id.
    pictures: HashMap<i64, u64>,
}

impl Sent {
    /// What to send now for `state` to be shown, at `now`: only what
    /// changed since last time (everything, the first time).
    pub(crate) fn replies(&mut self, state: &ControlState, now: SystemTime) -> Vec<Reply> {
        let controls = &state.controls;
        let mut replies = Vec::new();
        if self.slides != Some(controls.slides) {
            self.slides = Some(controls.slides);
            replies.push(Reply::Slides {
                previous: controls.slides.previous,
                next: controls.slides.next,
            });
        }
        if self.live.as_ref() != Some(&controls.live) {
            self.live = Some(controls.live.clone());
            replies.push(Reply::Live {
                live: controls.live.clone(),
            });
        }
        if self.macros.as_ref() != Some(&controls.macros) {
            self.macros = Some(controls.macros.clone());
            replies.push(Reply::Macros {
                macros: controls.macros.clone(),
            });
        }
        if self.props.as_ref() != Some(&controls.props) {
            self.props = Some(controls.props.clone());
            replies.push(Reply::Props {
                props: controls.props.clone(),
            });
        }
        for prop in &controls.props {
            if let Some(picture) = state.pictures.get(&prop.id)
                && self.pictures.get(&prop.id) != Some(&picture.number)
            {
                self.pictures.insert(prop.id, picture.number);
                replies.push(Reply::Picture {
                    prop: prop.id,
                    jpeg: picture.jpeg.to_string(),
                });
            }
        }
        if self.timers.as_ref() != Some(&controls.timers) {
            self.timers = Some(controls.timers.clone());
            replies.push(Reply::Timers {
                timers: controls
                    .timers
                    .iter()
                    .map(|timer| timer_reply(timer, now))
                    .collect(),
            });
        }
        replies
    }
}

fn timer_reply(timer: &TimerRow, now: SystemTime) -> TimerReply {
    let (running, left, until) = match &timer.time {
        TimerTime::Until(clock) => (false, None, Some(clock.clone())),
        TimerTime::Held(left) => (false, Some(*left), None),
        TimerTime::Running(zero) => {
            let left = match zero.duration_since(now) {
                Ok(left) => i64::try_from(left.as_millis()).unwrap_or(i64::MAX),
                Err(past) => -i64::try_from(past.duration().as_millis()).unwrap_or(i64::MAX),
            };
            (true, Some(left), None)
        }
    };
    TimerReply {
        id: timer.id,
        name: timer.name.clone(),
        running,
        left,
        until,
        keeps_counting: timer.keeps_counting,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/remote/controls.rs"]
mod tests;
