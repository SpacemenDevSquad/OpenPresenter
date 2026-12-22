//! What the output engine reports, and what it is told when it connects.

use crate::connection::LinkEvent;
use crate::controller::Controller;
use crate::ui;
use crate::ui::ConnectionState;
use protocol::{Command, Event, OutputState};
use slint::ComponentHandle;

impl Controller {
    /// Handles a message from the link thread.
    pub fn link_event(&mut self, event: LinkEvent) {
        match event {
            LinkEvent::Connecting => self.set_connection(ConnectionState::Connecting, ""),
            LinkEvent::Reconnecting => {
                self.set_connection(ConnectionState::Reconnecting, "");
                self.playback_changed(None);
            }
            LinkEvent::Failed(message) => self.set_connection(ConnectionState::Failed, &message),
            LinkEvent::WrongVersion(output_version) => self.wrong_version(&output_version),
            LinkEvent::OldEngine => self.old_engine(),
            LinkEvent::Welcome(state) => self.welcome(*state),
            LinkEvent::Event(Event::PresentationChanged { name, presentation }) => {
                // Usually our own presentation coming back; another client
                // (later, a remote) may also have loaded one.
                if presentation != self.presentation {
                    self.adopt(&name, presentation);
                }
            }
            LinkEvent::Event(Event::LiveChanged(live)) => {
                self.live = live;
                self.show_live();
                // Converted videos' copies go once off screen (ADR-0011).
                self.delete_old_copies();
                if std::mem::take(&mut self.follow_live) {
                    self.scroll_to_live();
                }
            }
            LinkEvent::Event(Event::DisplaysChanged { displays }) => {
                self.displays = displays;
                // A display added again has its outputs back.
                self.send_splits();
                self.show_displays();
                self.show_props_on();
                // A display capture's Display menu lists them (ADR-0013).
                self.show_live_section();
            }
            // Which props are on screen, for the quick menu and macros'
            // conditions (ADR-0014).
            LinkEvent::Event(Event::PropsChanged { props }) => {
                self.props_on_screen = props;
                self.show_props_on();
            }
            LinkEvent::Event(Event::PlaybackChanged(playback)) => self.playback_changed(playback),
        }
    }

    fn welcome(&mut self, state: OutputState) {
        self.set_connection(ConnectionState::Connected, "");
        self.displays = state.displays;
        self.props_on_screen = state.props;
        self.playback_changed(state.playback);
        self.show_displays();
        self.show_props_on();

        let first_connection = !self.connected_before;
        self.connected_before = true;
        if let Some(path) = self.file_to_open.take() {
            self.open_path(&path);
        } else if first_connection && !state.presentation.items.is_empty() {
            // The operator restarted while the output kept showing: take
            // over what's on screen.
            self.adopt(&state.name, state.presentation);
            self.live = state.live;
            self.show_live();
        } else if first_connection && self.reopen_last_file() {
            // The playlist open when OpenPresenter quit (ADR-0004).
        } else if !self.presentation.items.is_empty() {
            // The output engine restarted (it crashed): give it the
            // presentation and the live slide back.
            self.link.send(Command::LoadPresentation {
                name: self.presentation_name(),
                presentation: self.presentation.clone(),
            });
            if let Some(index) = self.live.slide {
                self.link.send(Command::GoToSlide { index });
                self.link.send(Command::SetClear {
                    on: self.live.clear,
                });
            }
            self.link.send(Command::SetBlack {
                on: self.live.black,
            });
        } else {
            self.live = state.live;
            self.show_live();
        }
        // The overlay is the operator's setting (ADR-0011).
        self.send_debug_overlay();
        // So is the sound device slides play through (ADR-0012).
        self.send_audio_output();
        // And the video decoder (ADR-0011).
        self.send_video_decoder();
        self.send_preview_look();
        // And how displays are split into outputs (ADR-0003).
        self.send_splits();
        // The output engine keeps no screens of its own (ADR-0010): send
        // them again even if they haven't changed here.
        self.display_screens.clear();
        self.link.send(Command::SetScreens {
            screens: Vec::new(),
        });
        self.send_screens();
        // So do the timers' texts (ADR-0010): read now if they weren't.
        self.quick_timers.sent = None;
        self.listed_timers();
        self.show_timers(false);
        if first_connection {
            // Pictures left from a crash or forced quit go, now that what
            // is on screen is known (ADR-0009).
            self.clean_up_sounds();
            // Videos left converting carry on, in the background (ADR-0011).
            self.resume_conversions();
        }
    }

    /// Sends each display's screen to the output engine (ADR-0010), from
    /// the database: after connecting, and whenever a display's choice or
    /// a screen changes. Also redraws the output preview.
    pub(crate) fn send_screens(&mut self) {
        let Some(database) = self.database() else {
            return;
        };
        let screens = database
            .designs(database::DesignKind::Screen)
            .unwrap_or_default();
        let chosen = database.display_screens().unwrap_or_default();
        let mut list: Vec<protocol::DisplayScreen> = chosen
            .into_iter()
            .filter_map(|(display, id)| {
                let (_, screen) = screens.iter().find(|(screen, _)| *screen == id)?;
                Some(protocol::DisplayScreen {
                    display,
                    screen: screen.clone(),
                })
            })
            .collect();
        list.sort_by(|a, b| a.display.cmp(&b.display));
        if list == self.display_screens {
            return;
        }
        self.display_screens = list.clone();
        self.link.send(Command::SetScreens { screens: list });
        self.show_preview();
    }

    fn set_connection(&self, state: ConnectionState, detail: &str) {
        if let Some(ui) = self.ui.upgrade() {
            let status = ui.global::<ui::Status>();
            status.set_connection(state);
            status.set_connection_detail(detail.into());
        }
    }

    /// The output engine is another version: the install is broken. Says
    /// so, then quits without asking (ADR-0001); nothing can be shown
    /// until it is reinstalled.
    fn wrong_version(&mut self, output_version: &str) {
        crate::controller::window::show_error(
            "Please reinstall OpenPresenter",
            &format!(
                "This window is version {}, but the output engine is {output_version}.",
                crate::cli::VERSION
            ),
        );
        self.finish_quitting();
        let _ = slint::quit_event_loop();
    }

    /// An output engine from v0.14 or earlier is running: it can't be told
    /// to quit, so the user quits it, and the operator quits too.
    fn old_engine(&mut self) {
        let process_list = if cfg!(target_os = "macos") {
            "Activity Monitor"
        } else if cfg!(windows) {
            "Task Manager"
        } else {
            "System Monitor"
        };
        crate::controller::window::show_error(
            "Quit the old output engine",
            &format!(
                "An older OpenPresenter output engine is still running. Quit \u{201c}openpresenter-output\u{201d} in {process_list}, then open OpenPresenter again."
            ),
        );
        self.finish_quitting();
        let _ = slint::quit_event_loop();
    }
}
