//! A mirror following its master (ADR-0024): its own playlist is set
//! aside for the master's, what it does live goes to the master, and when
//! mirroring ends its own playlist comes back as it was.

use super::wire::{Tags, ToMaster, ToMirror};
use crate::controller::{Controller, with_controller_later};
use crate::ui;
use model::Presentation;
use protocol::Command;
use slint::ComponentHandle;
use std::path::PathBuf;

/// The tabs, as `Navigation.current-tab` numbers them.
pub(super) const SHOW_TAB: i32 = 0;
const OVERLAYS_TAB: i32 = 2;
const MACROS_TAB: i32 = 4;

/// The Show sidebar's tabs, as `Navigation.sidebar-tab` numbers them.
const LIBRARY_SIDEBAR: i32 = 0;
const PLAYLIST_SIDEBAR: i32 = 1;
pub(super) const REFLOW_SIDEBAR: i32 = 2;

/// Said when a mirror tries to change what is live and may not.
const NO_LIVE_CONTROL: &str = "Live control is off on the master";

/// This OpenPresenter's own playlist while it mirrors another.
pub(crate) struct SetAside {
    file: Option<PathBuf>,
    presentation: Presentation,
    unsaved: bool,
    import_name: Option<String>,
}

impl Controller {
    /// The master's operator said something.
    pub(super) fn master_said(&mut self, message: ToMirror) {
        match message {
            ToMirror::Welcome {
                you,
                name,
                unsaved,
                mut playlist,
                tags,
                media,
                live,
            } => {
                self.forget_inputs();
                self.welcomed(you, name, &mut playlist, &tags, media, live);
                self.unsaved = unsaved;
                self.show_title();
            }
            ToMirror::Change { change, media } => {
                // The master says next whether it is saved.
                if self.is_mirror() {
                    self.apply_others_change(&change, media);
                }
            }
            ToMirror::Live(live) => {
                self.live = live;
                self.show_live();
            }
            ToMirror::People(people) => {
                if let Some(joined) = &mut self.mirroring.joined {
                    joined.people = people;
                }
                self.show_presence();
            }
            ToMirror::Quick(menu) => self.master_quick(menu),
            ToMirror::LiveControl(allowed) => {
                if let Some(joined) = &mut self.mirroring.joined {
                    joined.live_control = allowed;
                }
            }
            ToMirror::SendVideo { id, offset } => self.master_wants_video(&id, offset),
            ToMirror::PropPicture {
                id,
                width,
                height,
                rgba,
            } => self.master_prop_picture(id, width, height, &rgba),
            ToMirror::Inputs(inputs) => self.master_inputs(inputs),
            ToMirror::Preview { number, frame } => self.master_preview(number, frame),
            ToMirror::Title { name, unsaved } => {
                if self.is_mirror() {
                    self.import_name = Some(name);
                    self.unsaved = unsaved;
                    self.show_title();
                }
            }
        }
    }

    /// The master's playlist arrived: it replaces this one's until
    /// mirroring ends.
    fn welcomed(
        &mut self,
        you: u64,
        name: String,
        playlist: &mut Presentation,
        tags: &Tags,
        media: super::wire::Media,
        live: protocol::LiveState,
    ) {
        let Some(joined) = &mut self.mirroring.joined else {
            return;
        };
        joined.me = you;
        joined.stage = super::joining::Stage::Welcomed;
        if joined.set_aside.is_none() {
            joined.set_aside = Some(SetAside {
                file: self.file.take(),
                presentation: std::mem::take(&mut self.presentation),
                unsaved: self.unsaved,
                import_name: self.import_name.take(),
            });
        }
        tracing::info!("mirroring another OpenPresenter");
        // This computer's displays go blank: the master's show the
        // playlist.
        self.link.send(Command::LoadPresentation {
            name: String::new(),
            presentation: Presentation::default(),
        });
        self.link.send_elsewhere(Some(Box::new(|command| {
            with_controller_later(move |controller| controller.send_command_to_master(command));
        })));
        self.mirroring.known_media.clear();
        self.keep_media(media);
        tags.give(playlist);
        self.file = None;
        self.replace_presentation(std::mem::take(playlist));
        self.import_name = Some(name);
        self.mirroring.baseline = Some(self.presentation.clone());
        self.live = live;
        self.presentation_changed();
        self.editor_refresh();
        self.show_live();
        self.person_changed();
        self.holding_may_have_changed();
        self.show_master_quick();
        self.show_mirroring_role();
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Mirroring>().set_dialog_open(false);
        }
    }

    /// Something to do live, pressed here: the master does it. The
    /// playlist reaches it as changes, never whole.
    fn send_command_to_master(&mut self, command: Command) {
        if matches!(
            command,
            Command::LoadPresentation { .. } | Command::UpdatePresentation { .. }
        ) {
            return;
        }
        if !self.may_control_live() {
            return;
        }
        // The slide clicked must be where the master has it too.
        self.send_edits();
        if let Some(joined) = &self.mirroring.joined {
            joined.send(&ToMaster::Command(command));
        }
    }

    /// Whether the master lets this mirror change what is live; if not,
    /// a toast says so (once while it shows).
    pub(super) fn may_control_live(&mut self) -> bool {
        if self
            .mirroring
            .joined
            .as_ref()
            .is_none_or(|joined| joined.live_control)
        {
            return true;
        }
        self.show_toast_once(NO_LIVE_CONTROL);
        false
    }

    /// File → Save on a mirror: the master saves.
    pub(crate) fn save_on_master(&self) {
        if let Some(joined) = &self.mirroring.joined {
            joined.send(&ToMaster::Save);
        }
    }

    /// Connection → Stop Mirroring.
    pub fn stop_mirroring(&mut self) {
        self.leave_master();
    }

    /// Disconnects from the master, if connected, brings this
    /// OpenPresenter's own playlist back, and networking if it was on.
    pub(super) fn leave_master(&mut self) {
        self.drop_master();
        self.resume_network();
        self.show_presence();
    }

    /// Disconnects from the master, if connected, and brings this
    /// OpenPresenter's own playlist back.
    pub(super) fn drop_master(&mut self) {
        let Some(joined) = self.mirroring.joined.take() else {
            return;
        };
        joined.client.disconnect();
        self.forget_inputs();
        let Some(set_aside) = joined.set_aside else {
            return;
        };
        tracing::info!("stopped mirroring");
        self.link.send_elsewhere(None);
        if self.mirroring.hosting.mirrors.is_empty() {
            self.stop_baseline();
        }
        self.replace_presentation(set_aside.presentation);
        self.file = set_aside.file;
        self.unsaved = set_aside.unsaved;
        self.import_name = set_aside.import_name;
        self.live = protocol::LiveState::default();
        self.send_presentation(false);
        self.presentation_changed();
        self.editor_refresh();
        self.show_live();
        self.show_own_quick();
        self.show_mirroring_role();
    }

    /// Shows whether this OpenPresenter is a mirror: the parts a mirror
    /// may not use are hidden.
    pub(crate) fn show_mirroring_role(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let mirror = self.is_mirror();
        ui.global::<ui::Mirroring>().set_joined(mirror);
        let navigation = ui.global::<ui::Navigation>();
        if mirror {
            // Overlays, Macros and the library are hidden.
            if matches!(navigation.get_current_tab(), OVERLAYS_TAB | MACROS_TAB) {
                navigation.set_current_tab(SHOW_TAB);
            }
            if navigation.get_sidebar_tab() == LIBRARY_SIDEBAR {
                navigation.set_sidebar_tab(PLAYLIST_SIDEBAR);
            }
        }
    }
}
