//! The master's side of mirroring (ADR-0024): the mirrors pairing and
//! signed in, the playlist each is sent when it signs in, and what they
//! send. The master's playlist is the one that counts: a mirror's change
//! is applied here first, then passed on to the other mirrors.

use super::wire::{self, Person, Tags, ToMaster, ToMirror};
use crate::controller::Controller;
use network::MirrorEvent;
use protocol::Command;

/// The master's mirrors.
#[derive(Default)]
pub(crate) struct Hosting {
    /// Mirrors pairing now, with their codes.
    pub(crate) pairing: Vec<Pairing>,
    /// Mirrors signed in.
    pub(crate) mirrors: Vec<Mirror>,
    /// Live Input previews running for mirrors, by connection.
    pub(crate) previews: std::collections::HashMap<u64, super::live_inputs::MirrorPreview>,
}

/// A mirror pairing.
pub(crate) struct Pairing {
    pub(crate) connection: u64,
    pub(crate) name: String,
    pub(crate) code: String,
}

/// A mirror signed in.
pub(crate) struct Mirror {
    pub(crate) connection: u64,
    /// Its secret, which the paired list knows it by.
    pub(crate) key: String,
    /// The person at it.
    pub(crate) person: Person,
}

/// Whether a mirror may do `command` live. It may change what shows, but
/// not the displays, the sound or the master's settings; the playlist
/// reaches the master as changes, never whole.
fn mirror_may(command: &Command) -> bool {
    matches!(
        command,
        Command::GoToSlide { .. }
            | Command::Next
            | Command::Previous
            | Command::SetClear { .. }
            | Command::SetBlack { .. }
            | Command::SetDisplayBlack { .. }
            | Command::HideProp { .. }
            | Command::HideAllProps
            | Command::SetMediaPaused { .. }
            | Command::SeekMedia { .. }
    )
}

impl Controller {
    /// Something happened with a mirror.
    pub(crate) fn mirror_event(&mut self, event: MirrorEvent) {
        match event {
            MirrorEvent::Pairing {
                connection,
                name,
                code,
            } => {
                let pairing = &mut self.mirroring.hosting.pairing;
                match pairing
                    .iter_mut()
                    .find(|known| known.connection == connection)
                {
                    Some(known) => known.name = name,
                    None => pairing.push(Pairing {
                        connection,
                        name,
                        code,
                    }),
                }
            }
            MirrorEvent::PairingEnded { connection } => self
                .mirroring
                .hosting
                .pairing
                .retain(|pairing| pairing.connection != connection),
            MirrorEvent::Paired { name, key } => {
                self.keep_paired_mirror(&key, &name);
                tracing::info!(name, "a mirror paired");
            }
            MirrorEvent::SignedIn {
                connection,
                key,
                name,
            } => self.mirror_signed_in(connection, key, name),
            MirrorEvent::Left { connection } => {
                let mirrors = &mut self.mirroring.hosting.mirrors;
                let left = mirrors
                    .iter()
                    .position(|mirror| mirror.connection == connection)
                    .map(|index| mirrors.remove(index));
                self.mirroring.hosting.previews.remove(&connection);
                if let Some(left) = left {
                    self.show_toast(format!("{} left", left.person.name));
                }
                self.stop_receiving_from(Some(connection));
                if self.mirroring.hosting.mirrors.is_empty() && self.mirroring.joined.is_none() {
                    self.stop_baseline();
                }
                self.send_people();
                self.show_presence();
            }
            MirrorEvent::Data { connection, bytes } => {
                if let Some(message) = wire::decode::<ToMaster>(&bytes) {
                    self.mirror_said(connection, message);
                }
            }
        }
        self.show_mirror_devices();
    }

    /// A mirror signed in: it gets the playlist and everything it needs.
    fn mirror_signed_in(&mut self, connection: u64, key: String, name: String) {
        // What the others haven't seen yet goes to them first, so the new
        // mirror starts where they are.
        self.send_edits();
        self.start_baseline();
        self.holding_may_have_changed();
        tracing::info!(name, "a mirror signed in");
        self.show_toast(format!("{name} connected"));
        let person = Person {
            id: connection + 1,
            name,
            color: 0,
            slide: None,
            elements: Vec::new(),
            last_edit: 0,
        };
        let welcome = ToMirror::Welcome {
            you: person.id,
            name: self.file_display_name(),
            unsaved: self.unsaved,
            playlist: self.presentation.clone(),
            tags: Tags::of(&self.presentation),
            media: self.all_media(),
            live: self.live,
        };
        self.mirroring.hosting.mirrors.push(Mirror {
            connection,
            key,
            person,
        });
        if let Some(bytes) = wire::encode(&welcome) {
            self.send_to_mirror(connection, bytes);
        }
        self.send_people();
        self.send_live_control(Some(connection));
        self.send_quick_menu();
    }

    /// A signed-in mirror said something.
    fn mirror_said(&mut self, connection: u64, message: ToMaster) {
        match message {
            ToMaster::Me { name, color } => {
                if let Some(mirror) = self
                    .mirroring
                    .hosting
                    .mirrors
                    .iter_mut()
                    .find(|mirror| mirror.connection == connection)
                {
                    mirror.person.name = network::clean_name(&name);
                    mirror.person.color = color;
                }
                self.send_people();
                self.show_presence();
            }
            ToMaster::Change { change, media } => {
                // Passed on with the media it brought: the others may not
                // have it either.
                if let Some(bytes) = wire::encode(&ToMirror::Change {
                    change: change.clone(),
                    media: media.clone(),
                }) {
                    // Edits waiting here go to everyone first, as
                    // `apply_others_change` would send them.
                    self.send_edits();
                    self.send_to_mirrors(&bytes, Some(connection));
                }
                let videos = media.videos.clone();
                self.apply_others_change(&change, media);
                self.fetch_videos(connection, &videos);
                self.note_edit(connection + 1);
            }
            ToMaster::Holding { slide, elements } => {
                self.mirror_holds(connection, slide, elements);
            }
            ToMaster::VideoPart {
                media,
                offset,
                total,
                bytes,
            } => self.video_part(connection, media, offset, total, bytes),
            ToMaster::ListInputs => self.list_inputs_for(connection),
            ToMaster::Preview { number, wish } => {
                self.mirror_wants_preview(connection, number, wish);
            }
            ToMaster::Save => {
                // A playlist never saved is saved from the master, which
                // asks where.
                if self.file.is_some() {
                    self.file_save();
                }
            }
            ToMaster::Command(_) | ToMaster::Quick(_) if !self.mirrors_control_live() => {
                tracing::info!("a mirror asked to change what is live, which is off");
            }
            ToMaster::Quick(action) => self.mirror_pressed(action),
            ToMaster::Command(command) if mirror_may(&command) => {
                self.send_edits();
                self.link.send(command);
            }
            ToMaster::Command(command) => {
                tracing::warn!(?command, "a mirror asked for something it may not do");
            }
        }
    }

    /// A mirror opened a slide or took elements. Elements someone else
    /// already holds stay theirs.
    fn mirror_holds(&mut self, connection: u64, slide: Option<u64>, elements: Vec<u64>) {
        let taken: std::collections::HashSet<u64> = self
            .mirroring
            .hosting
            .mirrors
            .iter()
            .filter(|mirror| mirror.connection != connection)
            .flat_map(|mirror| mirror.person.elements.iter().copied())
            .chain(self.mirroring.holding.1.iter().copied())
            .collect();
        let Some(mirror) = self
            .mirroring
            .hosting
            .mirrors
            .iter_mut()
            .find(|mirror| mirror.connection == connection)
        else {
            return;
        };
        mirror.person.slide = slide;
        mirror.person.elements = elements
            .into_iter()
            .filter(|tag| !taken.contains(tag))
            .collect();
        self.send_people();
        self.show_presence();
    }

    /// Person `id` (0 for the master's) changed the playlist: their color
    /// becomes the highlight of the slides they are on.
    pub(super) fn note_edit(&mut self, id: u64) {
        if self.mirroring.last_editor == Some(id) {
            return;
        }
        self.mirroring.last_editor = Some(id);
        self.mirroring.edit_count += 1;
        let count = self.mirroring.edit_count;
        if id == 0 {
            self.mirroring.own_last_edit = count;
        } else if let Some(mirror) = self
            .mirroring
            .hosting
            .mirrors
            .iter_mut()
            .find(|mirror| mirror.connection + 1 == id)
        {
            mirror.person.last_edit = count;
        }
        self.send_people();
        self.show_presence();
    }

    /// Tells mirror `connection` (every mirror for `None`) whether it may
    /// change what is live.
    pub(super) fn send_live_control(&self, connection: Option<u64>) {
        let Some(bytes) = wire::encode(&ToMirror::LiveControl(self.mirrors_control_live())) else {
            return;
        };
        match connection {
            Some(connection) => self.send_to_mirror(connection, bytes),
            None => self.send_to_mirrors(&bytes, None),
        }
    }

    /// Networking stopped: every mirror is gone.
    pub(crate) fn mirrors_gone(&mut self) {
        let hosting = &mut self.mirroring.hosting;
        hosting.pairing.clear();
        hosting.mirrors.clear();
        hosting.previews.clear();
        self.stop_receiving_from(None);
        if self.mirroring.joined.is_none() {
            self.stop_baseline();
        }
        self.show_mirror_devices();
    }

    /// The title shows something new: mirrors show the name, and whether
    /// it is saved.
    pub(crate) fn mirroring_title_changed(&self, name: &str) {
        let title = ToMirror::Title {
            name: name.to_owned(),
            unsaved: self.unsaved,
        };
        if let Some(bytes) = wire::encode(&title) {
            self.send_to_mirrors(&bytes, None);
        }
    }

    /// What is on screen changed: mirrors show it.
    pub(crate) fn mirroring_live_changed(&self) {
        if let Some(bytes) = wire::encode(&ToMirror::Live(self.live)) {
            self.send_to_mirrors(&bytes, None);
        }
    }

    /// Tells every mirror who is editing.
    pub(super) fn send_people(&self) {
        let (slide, elements) = self.mirroring.holding.clone();
        let me = Person {
            id: 0,
            name: self.person_name(),
            color: super::people::color_to_number(self.person_color()),
            slide,
            elements,
            last_edit: self.mirroring.own_last_edit,
        };
        let people: Vec<Person> = std::iter::once(me)
            .chain(
                self.mirroring
                    .hosting
                    .mirrors
                    .iter()
                    .map(|mirror| mirror.person.clone()),
            )
            .collect();
        if let Some(bytes) = wire::encode(&ToMirror::People(people)) {
            self.send_to_mirrors(&bytes, None);
        }
    }

    /// This person's name or color changed: the others are told.
    pub(crate) fn person_changed(&mut self) {
        if let Some(joined) = &self.mirroring.joined {
            joined.send(&ToMaster::Me {
                name: self.person_name(),
                color: super::people::color_to_number(self.person_color()),
            });
        } else {
            self.send_people();
        }
    }

    pub(super) fn send_to_mirror(&self, connection: u64, bytes: Vec<u8>) {
        if let Some(server) = &self.network.server {
            server.send_to_mirror(connection, bytes);
        }
    }

    pub(super) fn send_to_mirrors(&self, bytes: &[u8], except: Option<u64>) {
        if self.mirroring.hosting.mirrors.is_empty() {
            return;
        }
        if let Some(server) = &self.network.server {
            server.send_to_mirrors(bytes, except);
        }
    }
}
