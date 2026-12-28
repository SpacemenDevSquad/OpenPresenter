//! What Controllers see and do (ADR-0023): Previous and Next, a chosen
//! slide, and the
//! quick menu's pinned macros, props and timers, as the Show tab has them.
//!
//! Nothing is gathered until a Controller first signs in to this server;
//! then props and timers are read, props drawn again for their pictures,
//! and every change is handed to the server, which sends each device only
//! what changed.

use crate::controller::Controller;
use macros::timers::counting::{self, State};
use model::{MacroSymbol, Presentation};
use network::{Controls, MacroButton, RemoteAction, SlideButtons, TimerRow, TimerTime};
use protocol::Command;
use slide_render::RenderedSlide;
use std::time::{Duration, SystemTime};

/// How long after a prop is changed in the Overlays tab remotes are sent
/// it: edits come in quick runs.
const PROPS_SETTLE: Duration = Duration::from_millis(500);

impl Controller {
    /// A Controller signed in. The first time on this server, props and
    /// timers are read, and props drawn so their pictures reach it.
    pub(crate) fn controller_signed_in(&mut self) {
        if self.network.controls_ready {
            return;
        }
        self.network.controls_ready = true;
        self.listed_timers();
        self.show_timers(true);
        self.redraw_props();
        self.send_controls();
        self.offer_playlist_to_remotes();
    }

    /// Hands the server what Controllers see now. It sends nothing if
    /// nothing changed.
    pub(crate) fn send_controls(&self) {
        // Mirrors see the same quick menu (ADR-0024).
        self.mirroring_quick_changed();
        if !self.network.controls_ready {
            return;
        }
        if let Some(server) = &self.network.server {
            server.set_controls(self.controls(SystemTime::now()));
        }
    }

    /// Gives Controllers prop `id`'s new picture.
    pub(crate) fn send_prop_picture(&self, id: i64, image: &RenderedSlide) {
        if self.network.controls_ready
            && let Some(server) = &self.network.server
        {
            server.set_prop_picture(id, image.width, image.height, image.rgba.clone());
        }
    }

    /// A design changed in the Overlays tab: if it is a prop, Controllers
    /// see it once the edits settle.
    pub(crate) fn props_changed_for_remotes(&self) {
        if !self.network.controls_ready || self.design_kind() != Some(database::DesignKind::Prop) {
            return;
        }
        self.network
            .props_settling
            .start(slint::TimerMode::SingleShot, PROPS_SETTLE, || {
                crate::controller::with_controller(|controller| controller.props_opened());
            });
    }

    fn controls(&self, now: SystemTime) -> Controls {
        // A run from a button is going.
        let running = |id| {
            self.macros
                .running
                .iter()
                .any(|run| run.macro_id == id && run.from_pin)
        };
        let macros = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .map(|entry| MacroButton {
                id: entry.id,
                name: entry.name.clone(),
                symbol: symbol_name(entry.symbol),
                running: running(entry.id),
            })
            .collect();
        let timers = self
            .quick_timers
            .list
            .iter()
            .flatten()
            .map(|listed| TimerRow {
                id: listed.id,
                name: listed.timer.name.clone(),
                time: timer_time(listed, now),
                keeps_counting: listed.timer.keep_counting,
            })
            .collect();
        Controls {
            slides: slide_buttons(&self.presentation, self.live.slide),
            live: self.live_for_remotes(),
            macros,
            props: self.remote_props(),
            timers,
        }
    }

    /// Does what a Controller asked, as the Show tab's keys and quick menu
    /// do. Previous and Next move only from the slide the remote saw live:
    /// sent again, or after someone else moved, they do nothing.
    pub(crate) fn perform_remote_action(&mut self, action: RemoteAction) {
        match action {
            RemoteAction::Next { from } => {
                if from == self.live_for_remotes() {
                    self.next();
                }
            }
            RemoteAction::Previous { from } => {
                if from == self.live_for_remotes() {
                    self.previous();
                }
            }
            RemoteAction::GoTo { playlist, slide } => {
                let copy = self.network.remote_copy.as_ref().map(|(_, copy)| copy);
                let offered = self.network.playlist_id.as_deref();
                if remote_slide(offered, copy, &self.presentation, &playlist, slide).is_some() {
                    // The operator didn't click it: the Show grid follows.
                    self.follow_live = true;
                    self.link.send(Command::GoToSlide { index: slide });
                }
            }
            // Only pinned macros are on remotes.
            RemoteAction::RunMacro { id } => {
                if self
                    .macros
                    .list
                    .iter()
                    .any(|entry| entry.id == id && entry.pinned)
                {
                    self.run_from_button(id);
                }
            }
            RemoteAction::SetProp { id, on } => self.set_prop(id, on),
            RemoteAction::SetTimer { id, running } => {
                if let Some(index) = self.timer_index(id) {
                    let counting = self
                        .quick_timers
                        .list
                        .as_ref()
                        .is_some_and(|list| matches!(list[index].state, State::Running(_)));
                    if counting != running {
                        self.timers_start_stop(index);
                    }
                }
            }
            RemoteAction::ResetTimer { id } => {
                if let Some(index) = self.timer_index(id) {
                    self.timers_reset(index);
                }
            }
        }
    }

    fn timer_index(&self, id: i64) -> Option<usize> {
        self.quick_timers
            .list
            .as_ref()?
            .iter()
            .position(|listed| listed.id == id)
    }
}

/// Which slide buttons go anywhere, with `live` live in `presentation`.
/// Slides turned off are skipped, as the output engine skips them.
pub(crate) fn slide_buttons(presentation: &Presentation, live: Option<usize>) -> SlideButtons {
    let usable: Vec<bool> = presentation.slides().map(|slide| !slide.disabled).collect();
    let any = |slides: &[bool]| slides.iter().any(|usable| *usable);
    match live {
        Some(index) => SlideButtons {
            previous: any(&usable[..index.min(usable.len())]),
            next: any(usable.get(index + 1..).unwrap_or_default()),
        },
        None => SlideButtons {
            previous: false,
            next: any(&usable),
        },
    }
}

/// Slide `slide` of the playlist a remote names `asked`, if it is the
/// offered one (`offered`, from the copy remotes have) and the open
/// playlist hasn't changed since: otherwise its numbers may be another
/// slide's.
fn remote_slide(
    offered: Option<&str>,
    copy: Option<&Presentation>,
    open: &Presentation,
    asked: &str,
    slide: usize,
) -> Option<usize> {
    let current = offered == Some(asked) && copy == Some(open);
    (current && slide < open.slide_count()).then_some(slide)
}

/// Where a timer is, for remotes.
fn timer_time(listed: &crate::controller::quick_timers::ListedTimer, now: SystemTime) -> TimerTime {
    match listed.state {
        State::Running(zero) => TimerTime::Running(zero),
        state => match counting::left(&listed.timer, state, now) {
            Some(left) => TimerTime::Held(left),
            None => TimerTime::Until(counting::shown_time(&listed.timer, state, now)),
        },
    }
}

/// The web remote's name for `symbol`: "play", "star"…
pub(crate) fn symbol_name(symbol: MacroSymbol) -> String {
    format!("{symbol:?}").to_lowercase()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/controls.rs"]
mod tests;
