//! Mirroring (ADR-0024): another OpenPresenter editing this one's playlist
//! live. The master hosts (`hosting`); a mirror joins it (`joining`). Both
//! keep the playlist as the others last saw it, and a moment after each
//! edit send what changed (`changes`), with the pictures, sounds and fonts
//! the others don't have yet (`media`).

pub(crate) mod changes;
mod computer_name;
mod following;
pub(crate) mod hosting;
pub(crate) mod joining;
mod media;
pub(crate) mod people;
mod place;
mod presence;
pub(crate) mod settings;
pub(crate) mod wire;

use crate::controller::{Controller, with_controller_later};
use model::Presentation;
use std::collections::HashSet;
use std::time::Duration;
use wire::{ToMaster, ToMirror};

/// How long after an edit it is sent: edits in quick succession, such as
/// typing, go together.
const SYNC_DELAY: Duration = Duration::from_millis(50);

/// Mirroring, hosted or joined.
#[derive(Default)]
pub(crate) struct MirroringState {
    /// The mirrors of this OpenPresenter.
    pub(crate) hosting: hosting::Hosting,
    /// The master this OpenPresenter mirrors.
    pub(crate) joined: Option<joining::Joined>,
    /// The playlist as the others last saw it, while anyone is connected.
    baseline: Option<Presentation>,
    /// Sends edits a moment after they are made.
    sync_timer: slint::Timer,
    /// The pictures, sounds and fonts the others have, by name.
    known_media: HashSet<String>,
    /// Counts connections to masters, to ignore an earlier one's news.
    joining_serial: u64,
}

impl Controller {
    /// True while this OpenPresenter mirrors another: its own playlist,
    /// library and files are set aside.
    pub(crate) fn is_mirror(&self) -> bool {
        self.mirroring
            .joined
            .as_ref()
            .is_some_and(joining::Joined::welcomed)
    }

    /// The playlist was edited here: sends the change a moment from now.
    pub(crate) fn mirroring_edited(&self) {
        if self.mirroring.baseline.is_none() {
            return;
        }
        self.mirroring
            .sync_timer
            .start(slint::TimerMode::SingleShot, SYNC_DELAY, || {
                with_controller_later(Controller::send_edits)
            });
    }

    /// Sends what changed since the others last saw the playlist.
    pub(crate) fn send_edits(&mut self) {
        self.mirroring.sync_timer.stop();
        let Some(baseline) = &self.mirroring.baseline else {
            return;
        };
        // Pasted and duplicated things are copies until now.
        model::retag_copies(&mut self.presentation);
        let Some(change) = changes::difference(baseline, &self.presentation) else {
            return;
        };
        self.mirroring.baseline = Some(self.presentation.clone());
        let media = self.media_to_share();
        if let Some(joined) = &self.mirroring.joined {
            joined.send(&ToMaster::Change { change, media });
        } else if let Some(bytes) = wire::encode(&ToMirror::Change { change, media }) {
            self.send_to_mirrors(&bytes, None);
        }
    }

    /// Applies a change someone else made, keeping what is open and
    /// selected here where it is. The undo history gets it too, so undo
    /// takes back only this person's changes.
    pub(crate) fn apply_others_change(&mut self, change: &changes::Change, media: wire::Media) {
        // Anything waiting here goes first, so it isn't taken for undoing
        // theirs.
        self.send_edits();
        self.keep_media(media);
        let place = self.place();
        changes::apply(&mut self.presentation, change);
        if let Some(baseline) = &mut self.mirroring.baseline {
            changes::apply(baseline, change);
        }
        self.presentation_history
            .change_every_state(|state| changes::apply(state, change));
        self.unsaved = true;
        self.send_presentation(true);
        self.presentation_changed();
        self.return_to(place);
    }

    /// Starts keeping the playlist as the others see it, if not already.
    fn start_baseline(&mut self) {
        if self.mirroring.baseline.is_none() {
            model::retag_copies(&mut self.presentation);
            self.mirroring.baseline = Some(self.presentation.clone());
        }
    }

    /// Nobody is connected any more.
    fn stop_baseline(&mut self) {
        self.mirroring.sync_timer.stop();
        self.mirroring.baseline = None;
        self.mirroring.known_media.clear();
    }
}
