//! Doing what the operator, or a key on a display, asks.

use crate::app::running::Running;
use crate::server::ClientEvent;
use protocol::{Command, Event, OutputState, ServerMessage};
use std::time::Instant;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, NamedKey};

/// Whether the app should keep running after a client event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Continue,
    Shutdown,
}

/// Whether a client of `app_version` is served: only one of this same
/// version, as both programs come from one install.
pub(crate) fn same_version(app_version: &str) -> bool {
    app_version == crate::VERSION
}

/// What a key on an output window does, as a protocol command: next and
/// previous, including the Page Down / Page Up that presentation clickers
/// send. Clear and black have no keys (the owner decided they belong in
/// macros, later). `Esc` does nothing: closing the output is the
/// operator's job.
fn command_for_key(key: Key<&str>) -> Option<Command> {
    match key {
        Key::Named(NamedKey::ArrowRight | NamedKey::Space | NamedKey::PageDown) => {
            Some(Command::Next)
        }
        Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => Some(Command::Previous),
        _ => None,
    }
}

impl Running {
    pub(crate) fn client_event(&mut self, event: ClientEvent) -> Outcome {
        match event {
            ClientEvent::Hello {
                id,
                app_version,
                client,
                sender,
            } => {
                if !same_version(&app_version) {
                    tracing::error!(
                        client = %client,
                        their_version = %app_version,
                        our_version = crate::VERSION,
                        "a client of another version connected; shutting down"
                    );
                    let _ = sender.send(ServerMessage::Rejected {
                        app_version: crate::VERSION.into(),
                    });
                    // Both programs come from one install, so this is a
                    // broken install or an old engine still running: the
                    // owner chose to stop both, and the operator says to
                    // reinstall. Quitting also makes way for the right
                    // engine next time.
                    return Outcome::Shutdown;
                }
                tracing::info!(client = %client, "client connected");
                let welcome = ServerMessage::Welcome {
                    state: Box::new(OutputState {
                        name: self.presentation_name.clone(),
                        presentation: self.presentation.clone(),
                        live: self.show.live(),
                        displays: self.displays.clone(),
                        props: self.props.report(),
                        playback: self.playback(),
                    }),
                };
                if sender.send(welcome).is_ok() {
                    self.clients.insert(id, sender);
                }
                Outcome::Continue
            }
            ClientEvent::Command { id, command } => {
                tracing::debug!(client = id, ?command, "command");
                self.apply_command(command)
            }
            ClientEvent::Gone { id } => {
                if self.clients.remove(&id).is_some() {
                    // The output keeps showing: a crashed operator must not
                    // take the projector down (ADR-0001).
                    tracing::info!("client disconnected; output keeps running");
                }
                Outcome::Continue
            }
        }
    }

    /// Carries out a command from a client or an output-window key.
    fn apply_command(&mut self, command: Command) -> Outcome {
        match command {
            Command::Shutdown => return Outcome::Shutdown,
            Command::LoadPresentation { name, presentation } => {
                self.set_presentation(name, presentation, false);
            }
            Command::UpdatePresentation { name, presentation } => {
                self.set_presentation(name, presentation, true);
            }
            Command::AddDisplay { display } => self.add_display_on_trial(display),
            Command::ConfirmDisplay { display } => self.confirm_display(&display),
            Command::RemoveDisplay { display } => self.remove_display(&display),
            Command::SetScreens { screens } => self.set_screens(screens),
            Command::MediaChanged { media } => self.media_changed(&media),
            Command::SetDebugOverlay { on } => self.set_debug_overlay(on),
            Command::SetCcliLicense { number } => self.set_ccli_license(number),
            Command::SetAudioOutput { device } => self.set_audio_output(device),
            Command::SetOutputLevel { percent } => self.set_output_level(percent),
            Command::SetSlideLevel { percent } => self.set_slide_level(percent),
            Command::SetMediaPaused { paused } => self.set_media_paused(paused),
            Command::SeekMedia { position_ms } => self.seek_media(position_ms),
            Command::SetVideoDecoder { decoder } => crate::video::decoders::use_decoder(decoder),
            Command::PopOutPreview { display, title } => {
                // Opened before the window thread next waits: windows need
                // the event loop.
                self.preview_requests
                    .push(crate::app::previews::PreviewRequest { display, title });
            }
            Command::SetPreviewLook { look } => self.set_preview_look(look),
            Command::SetDisplaySplits { splits } => self.set_display_splits(splits),
            Command::HighlightDisplay { display } => {
                self.highlight = display;
                // The ring is drawn by the next check, which has the event
                // loop needed to open its windows.
                self.next_check = Instant::now();
            }
            Command::SetClassText { class, text } => {
                if self.class_changes.set_text(&class, &text) {
                    self.shown_text_changed();
                }
            }
            Command::SetClassHidden { class, hidden } => {
                if self.class_changes.set_hidden(&class, hidden) {
                    self.shown_text_changed();
                }
            }
            Command::SetTimerTexts { timers } => {
                if self.live_texts.set_timers(timers) {
                    self.shown_text_changed();
                }
            }
            Command::ShowProp { .. } | Command::HideProp { .. } | Command::HideAllProps => {
                if self.props.apply(&command) {
                    self.broadcast(Event::PropsChanged {
                        props: self.props.report(),
                    });
                    self.update(Instant::now());
                }
            }
            live_command => {
                if self.show.apply(&live_command) {
                    self.broadcast(Event::LiveChanged(self.show.live()));
                    self.update(Instant::now());
                }
            }
        }
        Outcome::Continue
    }

    /// Sends an event to every client. Clients whose connection broke are
    /// forgotten.
    pub(crate) fn broadcast(&mut self, event: Event) {
        let message = ServerMessage::Event(event);
        self.clients
            .retain(|_, sender| sender.send(message.clone()).is_ok());
    }

    pub(crate) fn key_pressed(&mut self, event: &KeyEvent) {
        // Ignore auto-repeat so holding a key can't race through a deck.
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        if let Some(command) = command_for_key(event.logical_key.as_ref()) {
            self.apply_command(command);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/client_commands.rs"]
mod tests;
