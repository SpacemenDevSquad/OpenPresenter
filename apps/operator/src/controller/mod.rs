//! The operator's state and behavior: what's open, what's live, and what
//! every button and menu item does. Runs on the UI thread only.
//!
//! The library sidebar, its dialogs and Settings → Library are in the
//! `library` submodule.
//!
//! The output engine is the single source of truth for what is live
//! (ADR-0001): buttons and keys send commands, and the UI changes when the
//! output's events come back. The operator owns the presentation and its
//! file.

mod audio;
mod commands;
mod deck_defaults;
mod display_names;
mod dropped;
mod editor;
mod history;
mod images;
mod items;
mod labels;

pub use editor::{ColorTarget, Reorder};
pub use playlist::SlideAction;
mod designs;
mod library;
pub(crate) mod logging;
mod macros;
mod playback;
mod playlist;
mod powerpoint;
mod propresenter;
mod props;
mod quick_menu;
mod recent;
mod reflow;
mod saving;
mod show_drops;

mod sizes;
mod slides;
mod sounds;
mod themes;
mod ui_theme;
mod updates;
pub(crate) use updates::DELAY_AFTER_START as UPDATE_CHECK_DELAY;
mod videos;

use crate::connection::{Link, LinkEvent};
use crate::previews::{self, Drawn, Previews, Purpose};
use crate::{AppWindow, ConnectionState, DisplayData, ItemData, SlideData};
use model::{Item, LibraryDeck, Presentation, Slide, SlideSize};
use protocol::{Command, DisplayInfo, Event, LiveState, OutputState};
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Size of the grid images (16:9).
const THUMBNAIL_SIZE: (u32, u32) = (320, 180);

/// Width of the sidebar's output preview image.
const PREVIEW_WIDTH: u32 = 512;

/// Name sent for a presentation that hasn't been saved yet.
const UNTITLED: &str = "Untitled";

/// Everything the operator knows.
pub struct Controller {
    ui: slint::Weak<AppWindow>,
    link: Link,
    previews: Previews,

    file: Option<PathBuf>,
    presentation: Presentation,
    /// Bumped whenever the presentation changes, for thumbnails.
    version: u64,
    unsaved: bool,
    live: LiveState,
    displays: Vec<DisplayInfo>,
    /// The names the user gave displays, by label, as read (`None`: no
    /// name).
    display_names: std::cell::RefCell<std::collections::HashMap<String, Option<String>>>,
    /// The display shown in the sidebar preview.
    preview_display: Option<String>,
    preview_serial: u64,
    /// True after the first connection to the output engine.
    connected_before: bool,
    /// A file from the command line, opened once connected.
    file_to_open: Option<PathBuf>,
    /// One model per item, so thumbnails can be filled in as they arrive.
    slide_models: Vec<Rc<VecModel<SlideData>>>,
    /// The display on trial and when this window first saw it (ADR-0003).
    trial: Option<(String, std::time::Instant)>,
    /// Updates the trial countdown while a display is on trial.
    trial_timer: slint::Timer,
    /// Updates found, ignored, downloading or ready this session (ADR-0018).
    update_state: updates::UpdateState,

    /// The items the slide grid shows: the presentation's, or an opened
    /// library deck's.
    shown_items: Vec<Item>,
    /// The local database (ADR-0004), or why it couldn't be opened.
    database: Result<database::Database, String>,
    /// Whether the library sidebar is open.
    library_open: bool,
    /// What's typed in the library search box.
    library_query: String,
    /// The library's category filter.
    library_filter: database::CategoryFilter,
    /// Categories, as last read.
    categories: Vec<database::Category>,
    /// A library deck opened for viewing, instead of the presentation.
    viewing: Option<(database::DeckId, LibraryDeck)>,
    /// What the open library dialog is for.
    dialog: Option<library::Pending>,
    /// Decks waiting to be added to the library.
    adding: Option<library::AddQueue>,
    /// The slide editor (Edit tab).
    editor: editor::EditorState,
    /// Videos being converted in the background (ADR-0011).
    conversions: videos::Conversions,
    /// Saves the playlist every few seconds (ADR-0004).
    autosave_timer: slint::Timer,
    /// An autosave is being written.
    autosaving: bool,
    /// The Reflow tab (ADR-0006).
    reflow: reflow::ReflowState,
    /// The props on screen, as the output engine reports them (ADR-0014).
    props_on_screen: Vec<protocol::PropShown>,
    /// The props the quick menu lists.
    props: props::PropsState,
    /// The Macros tab's block canvas (ADR-0014).
    macros: macros::MacrosState,
    /// Each command's chosen key (ADR-0015), in the order of
    /// `crate::commands::COMMANDS`.
    command_choices: Vec<crate::commands::Choice>,
    /// Settings → Audio's dropdowns as last shown (ADR-0012).
    audio_choices: audio::AudioChoices,
    /// The open Playback window (ADR-0011).
    playback: Option<playback::PlaybackSession>,
    /// Counts Playback windows opened, to ignore a closed one's reports.
    playback_serial: u64,
    /// The screen each display uses, as last sent to the output engine
    /// (ADR-0010); the output preview draws the same.
    display_screens: Vec<protocol::DisplayScreen>,
    /// A PowerPoint import running in the background, and its cancel flag
    /// (ADR-0008).
    powerpoint_import: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Increases with every import preview the theme dialog asks for
    /// (ADR-0010); older ones are ignored.
    import_preview: u64,
    /// The Overlays tab's props and themes (ADR-0010).
    designs: designs::DesignsState,
    /// Undo history of the playlist.
    presentation_history: history::History<Presentation>,
    /// Undo history of the opened library deck.
    deck_history: history::History<LibraryDeck>,
    /// What was last copied (a slide or an element).
    clipboard: Option<slides::Clipboard>,
    /// The item selected in the Playlist tab: new decks and dividers go
    /// after it.
    playlist_selected: Option<usize>,
    /// The name of an imported playlist that hasn't been saved yet (shown
    /// in the title and offered by Save As).
    import_name: Option<String>,
    /// Next or Previous was pressed: when the new live slide arrives, the
    /// grid scrolls to it, so the operator doesn't have to follow along by
    /// hand. A click doesn't scroll (the slide is already in view).
    follow_live: bool,
    /// The divider whose color is being changed, and the color it had.
    divider_edit: Option<(usize, model::Color)>,
    /// Slides selected in the Show grid (numbers across what it shows),
    /// in order.
    slide_selection: Vec<usize>,
    /// Where a Shift-click range starts: the last plain or ⌘-clicked slide.
    selection_anchor: Option<usize>,
    /// What the selection belongs to: `None` for the playlist, or the
    /// opened library deck. A different one clears the selection.
    selection_source: Option<database::DeckId>,
    /// The slides the Set Label dialog is for, and the color chosen so
    /// far.
    label_edit: Option<(Vec<usize>, model::Color)>,
}

impl Controller {
    /// Creates the controller. Files opened from the system come through
    /// [`Controller::open_files`].
    pub fn new(ui: &AppWindow, link: Link, previews: Previews) -> Self {
        let mut controller = Self {
            ui: ui.as_weak(),
            link,
            previews,
            file: None,
            presentation: Presentation::default(),
            version: 0,
            unsaved: false,
            live: LiveState::default(),
            displays: Vec::new(),
            display_names: Default::default(),
            preview_display: None,
            preview_serial: 0,
            connected_before: false,
            file_to_open: None,
            slide_models: Vec::new(),
            trial: None,
            trial_timer: slint::Timer::default(),
            update_state: updates::UpdateState::default(),
            shown_items: Vec::new(),
            database: database::default_path()
                .and_then(|path| database::Database::open(&path))
                .map_err(|error| {
                    tracing::error!(%error, "could not open the library database");
                    error.to_string()
                }),
            library_open: true,
            library_query: String::new(),
            library_filter: database::CategoryFilter::All,
            categories: Vec::new(),
            viewing: None,
            dialog: None,
            adding: None,
            editor: editor::EditorState::default(),
            display_screens: Vec::new(),
            conversions: videos::Conversions::default(),
            playback: None,
            audio_choices: audio::AudioChoices::default(),
            reflow: reflow::ReflowState::default(),
            props_on_screen: Vec::new(),
            props: props::PropsState::default(),
            macros: macros::MacrosState::default(),
            command_choices: Vec::new(),
            autosave_timer: slint::Timer::default(),
            autosaving: false,
            playback_serial: 0,
            powerpoint_import: None,
            import_preview: 0,
            designs: designs::DesignsState::default(),
            presentation_history: history::History::default(),
            deck_history: history::History::default(),
            clipboard: None,
            playlist_selected: None,
            import_name: None,
            follow_live: false,
            divider_edit: None,
            slide_selection: Vec::new(),
            selection_anchor: None,
            selection_source: None,
            label_edit: None,
        };
        controller.attach_editor();
        controller.attach_designs();
        controller.restart_autosave();
        controller.show_recent_files();
        // The Show tab shows the pinned macros (ADR-0014).
        controller.load_macros();
        // The command keys, before any key is pressed (ADR-0015).
        controller.load_commands();
        controller
    }

    /// Brings the window to the front, for a file opened from the system or
    /// a second copy started.
    pub fn bring_to_front(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let window = ui.window();
            window.set_minimized(false);
            if let Err(error) = window.show() {
                tracing::warn!(%error, "couldn't bring the window to the front");
            }
        }
    }

    /// A link on Settings → Credits was clicked (ADR-0016): it opens in
    /// the browser.
    pub fn open_web_link(&self, url: &str) {
        if let Err(error) = powerpoint::open_link(url) {
            show_error("Couldn't open the link", &error.to_string());
        }
    }

    // ---------------------------------------------------------------------
    // From the output engine
    // ---------------------------------------------------------------------

    /// Handles a message from the link thread.
    pub fn link_event(&mut self, event: LinkEvent) {
        match event {
            LinkEvent::Connecting => self.set_connection(ConnectionState::Connecting, ""),
            LinkEvent::Reconnecting => self.set_connection(ConnectionState::Reconnecting, ""),
            LinkEvent::Failed(message) => self.set_connection(ConnectionState::Failed, &message),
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
        }
    }

    fn welcome(&mut self, state: OutputState) {
        self.set_connection(ConnectionState::Connected, "");
        self.displays = state.displays;
        self.props_on_screen = state.props;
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
        // The output engine keeps no screens of its own (ADR-0010): send
        // them again even if they haven't changed here.
        self.display_screens.clear();
        self.link.send(Command::SetScreens {
            screens: Vec::new(),
        });
        self.send_screens();
        if first_connection {
            // Pictures left from a crash or forced quit go, now that what
            // is on screen is known (ADR-0009).
            self.clean_up_images();
            // Videos left converting carry on, in the background (ADR-0011).
            self.resume_conversions();
        }
    }

    /// Sends each display's screen to the output engine (ADR-0010), from
    /// the database: after connecting, and whenever a display's choice or
    /// a screen changes. Also redraws the output preview.
    pub(super) fn send_screens(&mut self) {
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

    /// Makes `presentation` the open one, saved as it is, with a fresh undo
    /// history.
    fn replace_presentation(&mut self, presentation: Presentation) {
        self.slide_selection.clear();
        self.selection_anchor = None;
        self.divider_edit = None;
        self.presentation_history.reset(presentation.clone());
        self.presentation = presentation;
        self.unsaved = false;
        self.playlist_selected = None;
        self.import_name = None;
    }

    /// Takes over a presentation that the output engine already has.
    fn adopt(&mut self, name: &str, presentation: Presentation) {
        let path = Path::new(name);
        self.file = (path.extension().is_some_and(|extension| extension == "opp")
            && path.is_file())
        .then(|| path.to_path_buf());
        self.replace_presentation(presentation);
        self.presentation_changed();
    }

    // ---------------------------------------------------------------------
    // From the UI
    // ---------------------------------------------------------------------

    /// A slide was clicked. An opened library deck is view only.
    pub fn go_to(&mut self, index: usize) {
        // An arrow key at the last slide changes nothing, so no live slide
        // comes back to clear this; a click mustn't scroll.
        self.follow_live = false;
        if self.viewing.is_none() {
            self.link.send(Command::GoToSlide { index });
        }
    }

    /// Next slide.
    pub fn next(&mut self) {
        self.follow_live = true;
        self.link.send(Command::Next);
    }

    /// Previous slide.
    pub fn previous(&mut self) {
        self.follow_live = true;
        self.link.send(Command::Previous);
    }

    /// Scrolls the Show grid to the live slide: its deck at the top, and
    /// further down if the slide's row would be out of view.
    fn scroll_to_live(&self) {
        if self.viewing.is_some() {
            return;
        }
        let Some(index) = self.live.slide else {
            return;
        };
        if let Some((item_index, position)) = slides::locate_slide(&self.presentation.items, index)
        {
            self.scroll_grid_to(item_index, Some(position));
        }
    }

    /// The "Add display" dialog points at a display (or at none, with an
    /// empty label): ring it in red on the output side (ADR-0003).
    pub fn highlight_display(&self, label: &str) {
        self.link.send(Command::HighlightDisplay {
            display: (!label.is_empty()).then(|| label.to_string()),
        });
    }

    /// "Add display" → OK: starts the 15-second trial. The confirmation
    /// dialog opens when the output reports the display on trial.
    pub fn add_display(&self, label: &str) {
        if !label.is_empty() {
            self.link.send(Command::AddDisplay {
                display: label.to_string(),
            });
        }
    }

    /// A display's Remove button.
    pub fn remove_display(&self, label: &str) {
        self.link.send(Command::RemoveDisplay {
            display: label.to_string(),
        });
    }

    /// The confirmation dialog's Keep button.
    pub fn keep_trial_display(&mut self) {
        if let Some((label, _)) = self.trial.take() {
            self.link.send(Command::ConfirmDisplay { display: label });
        }
        self.show_trial();
    }

    /// The confirmation dialog's Revert button.
    pub fn revert_trial_display(&mut self) {
        if let Some((label, _)) = self.trial.take() {
            self.link.send(Command::RemoveDisplay { display: label });
        }
        self.show_trial();
    }

    /// Called a few times a second while a display is on trial, to update
    /// the countdown. The output engine itself removes the display when the
    /// time is up, even if this window is hidden.
    pub fn tick_trial(&mut self) {
        self.show_trial();
    }

    fn show_trial(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        match &self.trial {
            Some((label, started)) => {
                let left =
                    protocol::DISPLAY_TRIAL_SECONDS.saturating_sub(started.elapsed().as_secs());
                ui.set_trial_display(self.display_name(label).into());
                ui.set_trial_seconds_left(left as i32);
            }
            None => {
                ui.set_trial_display(String::new().into());
                self.trial_timer.stop();
            }
        }
    }

    /// The sidebar's ◀ (-1) and ▶ (+1) buttons.
    pub fn cycle_preview(&mut self, step: isize) {
        let with_output: Vec<&DisplayInfo> = self
            .displays
            .iter()
            .filter(|display| display.has_output)
            .collect();
        if with_output.is_empty() {
            return;
        }
        let current = with_output
            .iter()
            .position(|display| Some(&display.label) == self.preview_display.as_ref())
            .unwrap_or(0) as isize;
        let next = (current + step).rem_euclid(with_output.len() as isize) as usize;
        self.preview_display = Some(with_output[next].label.clone());
        self.show_preview();
    }

    /// File → New.
    pub fn file_new(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        self.file = None;
        self.replace_presentation(Presentation::default());
        self.send_presentation(false);
        self.presentation_changed();
        self.clean_up_images();
    }

    /// File → Open….
    pub fn file_open(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open presentation")
            .add_filter(
                "OpenPresenter presentation",
                &[presentation_file::EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        self.open_path(&path);
    }

    fn open_path(&mut self, path: &Path) {
        if path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case(presentation_file::BUNDLE_EXTENSION)
        }) {
            self.open_bundle(path);
            return;
        }
        match presentation_file::load(path) {
            Ok((presentation, images, sounds)) => {
                tracing::info!(file = %path.display(), "opened presentation");
                // Its pictures go into the database first: the output reads
                // them from there (ADR-0009). Its sounds too (ADR-0012).
                self.store_images(&images);
                self.store_sounds(sounds);
                self.file = Some(path.to_path_buf());
                self.remember_recent(path);
                self.replace_presentation(presentation);
                self.send_presentation(false);
                self.presentation_changed();
                // The previous playlist's pictures go, unless still used.
                self.clean_up_images();
            }
            Err(error) => show_error("Couldn't open the presentation", &error.to_string()),
        }
    }

    /// Opens a playlist bundle (ADR-0004) as a new playlist: it has no
    /// file (bundles are only read), so it is unsaved and Save asks where,
    /// suggesting the bundle's name. Its videos are copied into the video
    /// folder in the background. Not listed in Open Recent.
    fn open_bundle(&mut self, path: &Path) {
        let mut bundle = match presentation_file::load_bundle(path) {
            Ok(bundle) => bundle,
            Err(error) => {
                show_error("Couldn't open the bundle", &error.to_string());
                return;
            }
        };
        tracing::info!(file = %path.display(), videos = bundle.videos.len(), "opened a bundle");
        self.store_images(&bundle.images);
        self.store_sounds(std::mem::take(&mut bundle.sounds));
        let presentation = std::mem::take(&mut bundle.data);
        self.file = None;
        self.replace_presentation(presentation);
        self.unsaved = true;
        self.import_name = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned());
        self.send_presentation(false);
        self.presentation_changed();
        self.clean_up_images();
        self.unpack_videos(bundle);
    }

    /// File → Import Playlist → OpenPresenter Bundle (.opb)… (ADR-0004):
    /// opens a bundle as a new playlist.
    pub fn file_import_bundle(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import a playlist bundle")
            .add_filter(
                "OpenPresenter bundle",
                &[presentation_file::BUNDLE_EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        self.open_bundle(&path);
    }

    /// File → Export → OpenPresenter Bundle (.opb)… (ADR-0004): the
    /// playlist with its pictures and videos, in one file to take to
    /// another computer. Videos that are missing are named first, and left
    /// out only if the user agrees.
    pub fn file_export_bundle(&mut self) {
        // No videos: a bundle adds nothing to a playlist file (.opp).
        // Sounds don't count: they travel in .opp files (ADR-0012).
        if model::videos_used(self.presentation.slides()).is_empty() {
            let answer = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("This playlist has no videos")
                .set_description(
                    "A bundle is for taking a playlist's videos along. Without videos, a \
                     playlist file (.opp) holds the same and can be saved to.",
                )
                .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
                    "Save As .opp…".into(),
                    "Export Anyway".into(),
                    "Cancel".into(),
                ))
                .show();
            match answer {
                rfd::MessageDialogResult::Custom(choice) if choice == "Save As .opp…" => {
                    self.file_save_as();
                    return;
                }
                rfd::MessageDialogResult::Yes => {
                    self.file_save_as();
                    return;
                }
                rfd::MessageDialogResult::Custom(choice) if choice == "Export Anyway" => {}
                rfd::MessageDialogResult::No => {}
                _ => return,
            }
        }
        let missing = self.missing_videos(self.presentation.slides());
        if !missing.is_empty() {
            let answer = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title("Some videos are missing")
                .set_description(format!(
                    "These videos aren't in OpenPresenter's video folder, so they can't go in \
                     the bundle:\n\n{}\n\nExport without them? Their slides will show \
                     \"Video File Missing\".",
                    missing.join("\n")
                ))
                .set_buttons(rfd::MessageButtons::OkCancelCustom(
                    "Export".into(),
                    "Cancel".into(),
                ))
                .show();
            if !matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Export") {
                return;
            }
        }
        let name = self
            .file
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.import_name.clone())
            .unwrap_or_else(|| "Playlist".into());
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export playlist bundle")
            .add_filter(
                "OpenPresenter bundle",
                &[presentation_file::BUNDLE_EXTENSION],
            )
            .set_file_name(format!("{name}.{}", presentation_file::BUNDLE_EXTENSION))
            .save_file()
        else {
            return;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::BUNDLE_EXTENSION)
        {
            path.set_extension(presentation_file::BUNDLE_EXTENSION);
        }
        let presentation = self.presentation.clone();
        let images = self.images_of(presentation.slides());
        let videos = self.library_videos(presentation.slides());
        // Its sounds travel inside, as in a playlist file (ADR-0012).
        let sound_files = self.sound_files(presentation.slides());
        // Copying the videos in can take a while: in the background.
        let spawned = std::thread::Builder::new()
            .name("export-bundle".into())
            .spawn(move || {
                let sounds = sounds::read_sounds(sound_files);
                let result =
                    presentation_file::save_bundle(&path, &presentation, &images, &sounds, &videos);
                let _ = slint::invoke_from_event_loop(move || match result {
                    Ok(()) => tracing::info!(
                        file = %path.display(),
                        videos = videos.len(),
                        "exported a bundle"
                    ),
                    Err(error) => show_error("Couldn't export the bundle", &error.to_string()),
                });
            });
        if let Err(error) = spawned {
            show_error("Couldn't export the bundle", &error.to_string());
        }
    }

    /// File → Save. Returns false if nothing was saved.
    pub fn file_save(&mut self) -> bool {
        match self.file.clone() {
            Some(path) => self.save_to(&path),
            None => self.file_save_as(),
        }
    }

    /// File → Save As…. Returns false if nothing was saved.
    pub fn file_save_as(&mut self) -> bool {
        let default_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                let name = self.import_name.as_deref().unwrap_or("Presentation");
                format!("{name}.{}", presentation_file::EXTENSION)
            });
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Save presentation")
            .add_filter(
                "OpenPresenter presentation",
                &[presentation_file::EXTENSION],
            )
            .set_file_name(default_name)
            .save_file()
        else {
            return false;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::EXTENSION)
        {
            path.set_extension(presentation_file::EXTENSION);
        }
        self.save_to(&path)
    }

    fn save_to(&mut self, path: &Path) -> bool {
        let images = self.images_of(self.presentation.slides());
        // Its sounds go inside, like its pictures (ADR-0012).
        let sounds = self.packed_sounds(self.presentation.slides());
        match presentation_file::save(path, &self.presentation, &images, &sounds) {
            Ok(()) => {
                tracing::info!(file = %path.display(), "saved presentation");
                let renamed = self.file.as_deref() != Some(path);
                self.file = Some(path.to_path_buf());
                self.unsaved = false;
                if renamed {
                    // A new file: it joins the recent files (ADR-0004).
                    self.remember_recent(path);
                    self.send_presentation(true);
                }
                self.show_title();
                true
            }
            Err(error) => {
                show_error("Couldn't save the presentation", &error.to_string());
                false
            }
        }
    }

    /// Quit (menu, Cmd+Q, window close). Returns false if the user chose
    /// to keep working.
    pub fn quit(&mut self) -> bool {
        self.divider_color_done();
        if !self.confirm_discard() {
            return false;
        }
        // A normal quit closes the output engine too (ADR-0001), and the
        // open playlist's pictures leave the database (ADR-0009).
        self.link.shutdown();
        self.remember_last_file();
        self.delete_copies_on_quit();
        self.presentation = Presentation::default();
        self.presentation_history.reset(Presentation::default());
        self.viewing = None;
        self.clipboard = None;
        self.clean_up_images();
        true
    }

    /// Asks what to do with unsaved changes. Returns true if it's fine to
    /// continue (saved, or the user chose to discard them).
    fn confirm_discard(&mut self) -> bool {
        if !self.unsaved {
            return true;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Unsaved changes")
            .set_description("Save the changes to this presentation first?")
            .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
                "Save".into(),
                "Don't Save".into(),
                "Cancel".into(),
            ))
            .show();
        match answer {
            rfd::MessageDialogResult::Custom(choice) if choice == "Save" => self.file_save(),
            rfd::MessageDialogResult::Custom(choice) if choice == "Don't Save" => true,
            rfd::MessageDialogResult::Yes => self.file_save(),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    // ---------------------------------------------------------------------
    // Drawing finished
    // ---------------------------------------------------------------------

    /// A preview image was drawn.
    pub fn drawn(&mut self, drawn: Drawn) {
        if let Purpose::Editor { serial } = drawn.purpose {
            self.editor_drawn(serial, drawn);
            return;
        }
        if let Purpose::Sprite { drag, index } = drawn.purpose {
            self.sprite_drawn(drag, index, &drawn.image);
            return;
        }
        if let Purpose::CropWhole { serial } = drawn.purpose {
            self.crop_whole_drawn(serial, &drawn.image);
            return;
        }
        if let Purpose::ImportPreview { serial } = drawn.purpose {
            self.theme_preview_drawn(serial, &drawn.image);
            return;
        }
        if let Purpose::Prop { version, index } = drawn.purpose {
            self.prop_drawn(version, index, &drawn.image);
            return;
        }
        if let Purpose::Design { version, index } = drawn.purpose {
            self.design_thumbnail_drawn(version, index, &drawn.image);
            return;
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let image = to_slint_image(&drawn.image);
        match drawn.purpose {
            Purpose::Thumbnail { version, index } => {
                if version != self.version {
                    return;
                }
                let Some((model, row)) = self.locate(index) else {
                    return;
                };
                if let Some(mut data) = model.row_data(row) {
                    data.thumbnail = image;
                    data.has_thumbnail = true;
                    model.set_row_data(row, data);
                }
            }
            Purpose::OutputPreview { serial } => {
                if serial == self.preview_serial {
                    ui.set_preview_image(image);
                    ui.set_has_preview(true);
                }
            }
            Purpose::Editor { .. }
            | Purpose::Sprite { .. }
            | Purpose::CropWhole { .. }
            | Purpose::Design { .. }
            | Purpose::Prop { .. }
            | Purpose::ImportPreview { .. } => {}
        }
    }

    /// The item model and row that hold slide `index` of the grid.
    fn locate(&self, mut index: usize) -> Option<(&Rc<VecModel<SlideData>>, usize)> {
        for (item, model) in self.shown_items.iter().zip(&self.slide_models) {
            if index < item.slides.len() {
                return Some((model, index));
            }
            index -= item.slides.len();
        }
        None
    }

    // ---------------------------------------------------------------------
    // Showing state in the UI
    // ---------------------------------------------------------------------

    fn presentation_name(&self) -> String {
        self.file
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| UNTITLED.to_string())
    }

    fn send_presentation(&self, keep_live: bool) {
        let name = self.presentation_name();
        let presentation = self.presentation.clone();
        self.link.send(if keep_live {
            Command::UpdatePresentation { name, presentation }
        } else {
            Command::LoadPresentation { name, presentation }
        });
    }

    /// The presentation changed: rebuilds the grid (unless a library deck
    /// is open), the title and the preview.
    fn presentation_changed(&mut self) {
        if self.viewing.is_none() {
            self.show_grid();
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let count = self.presentation.slide_count();
        let item_count = self.presentation.items.len();
        ui.set_playlist_summary(
            format!(
                "{item_count} {} · {count} {}",
                if item_count == 1 { "item" } else { "items" },
                if count == 1 { "slide" } else { "slides" },
            )
            .into(),
        );
        self.show_title();
        self.show_preview();
        self.show_playlist();
    }

    /// Fills the slide grid with the presentation, or with the opened
    /// library deck, and asks for thumbnails.
    fn show_grid(&mut self) {
        self.version += 1;
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.shown_items = match &self.viewing {
            Some((_, deck)) => vec![deck.to_item()],
            None => self.presentation.items.clone(),
        };
        ui.set_viewing_deck(
            self.viewing
                .as_ref()
                .map(|(_, deck)| deck.title.clone())
                .unwrap_or_default()
                .into(),
        );
        self.slide_models.clear();
        let mut items = Vec::new();
        let mut index = 0;
        for item in &self.shown_items {
            let slide_size = item.slide_size;
            // Only a section's first slide shows its label (ADR-0005).
            let starts = model::section_starts(&item.slides);
            let slides: Vec<SlideData> = item
                .slides
                .iter()
                .zip(starts)
                .enumerate()
                .map(|(place, (slide, starts_section))| {
                    let label = slide.label.as_ref();
                    let data = SlideData {
                        index: index as i32,
                        number: place as i32 + 1,
                        text: slide.text().into(),
                        thumbnail: slint::Image::default(),
                        has_thumbnail: false,
                        selected: false,
                        has_label: label.is_some(),
                        label_color: label
                            .map(|label| editor::to_slint_color(label.color))
                            .unwrap_or_default(),
                        label: label
                            .filter(|_| starts_section)
                            .map(|label| label.name.clone())
                            .unwrap_or_default()
                            .into(),
                        disabled: slide.disabled,
                    };
                    self.previews.request(previews::Job {
                        purpose: Purpose::Thumbnail {
                            version: self.version,
                            index,
                        },
                        slide: slide.clone(),
                        slide_size,
                        caret_box: None,
                        width: THUMBNAIL_SIZE.0,
                        height: THUMBNAIL_SIZE.1,
                    });
                    index += 1;
                    data
                })
                .collect();
            let model = Rc::new(VecModel::from(slides));
            self.slide_models.push(model.clone());
            let (divider, color) = match item.kind {
                model::ItemKind::Divider { color } => (true, editor::to_slint_color(color)),
                model::ItemKind::Deck => (false, slint::Color::default()),
            };
            items.push(ItemData {
                title: item.title.clone().into(),
                slides: ModelRc::from(model),
                divider,
                color,
            });
        }
        ui.set_items(ModelRc::new(VecModel::from(items)));
        let source = self.viewing.as_ref().map(|(id, _)| *id);
        if source != self.selection_source {
            self.selection_source = source;
            self.slide_selection.clear();
            self.selection_anchor = None;
        }
        self.show_slide_selection();
        self.editor_refresh();
        // The Reflow tab lists the same slides (ADR-0006).
        self.show_reflow();
    }

    /// The slide size of slide `index` of what the grid shows: its deck's
    /// (ADR-0005). The default size if there is no such slide.
    pub(super) fn slide_size_at(&self, index: usize) -> SlideSize {
        match &self.viewing {
            Some((_, deck)) => deck.slide_size,
            None => self
                .presentation
                .slides_with_decks()
                .nth(index)
                .map(|(_, deck)| deck.slide_size)
                .unwrap_or_default(),
        }
    }

    /// The presentation's file name, or "Untitled".
    fn file_display_name(&self) -> String {
        self.file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.import_name.clone())
            .unwrap_or_else(|| UNTITLED.to_string())
    }

    fn show_title(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let name = self.file_display_name();
        let marker = if self.unsaved { " •" } else { "" };
        ui.set_window_title(format!("{name}{marker} — OpenPresenter").into());
        // The top bar and the playlist's heading leave out the extension.
        let short_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or(name);
        ui.set_playlist_name(format!("{short_name}{marker}").into());
    }

    fn show_live(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_live_slide(self.live.slide.map_or(-1, |index| index as i32));
        self.show_preview();
    }

    /// The Settings → Displays page opened: shows the displays again, with
    /// the screens as they are now in the Overlays tab.
    pub fn displays_settings_shown(&mut self) {
        self.show_displays();
    }

    /// A display's screen was chosen in Settings → Displays: `index` 0 is
    /// the default look, then the screens in Overlays order (ADR-0010).
    pub fn set_display_screen(&mut self, label: &str, index: usize) {
        let (screens, _) = self.display_screens();
        let screen = index
            .checked_sub(1)
            .and_then(|index| screens.get(index))
            .map(|(id, _)| *id);
        self.set_screen_of(label, screen);
    }

    /// Gives display `label` screen `screen` (`None`: the default look),
    /// remembered, and sends the displays' screens (ADR-0010; also the
    /// "set display X to screen X" block, ADR-0014).
    pub(super) fn set_screen_of(&mut self, label: &str, screen: Option<database::DesignId>) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_display_screen(label, screen)
        {
            show_error("Couldn't save the display's screen", &error.to_string());
        }
        self.show_displays();
        self.send_screens();
    }

    /// The screens (id and name, in Overlays order) and the screen each
    /// display uses, from the database.
    fn display_screens(
        &self,
    ) -> (
        Vec<(database::DesignId, String)>,
        std::collections::HashMap<String, database::DesignId>,
    ) {
        let Some(database) = self.database() else {
            return Default::default();
        };
        let screens = database
            .design_names(database::DesignKind::Screen)
            .unwrap_or_default();
        let chosen = database.display_screens().unwrap_or_default();
        (screens, chosen)
    }

    fn show_displays(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        // Each display's screen (ADR-0010): "Default", then the screens.
        let (screens, chosen) = self.display_screens();
        let mut names = vec![slint::SharedString::from("Default")];
        names.extend(
            screens
                .iter()
                .map(|(_, name)| slint::SharedString::from(name.as_str())),
        );
        ui.set_screen_names(ModelRc::new(VecModel::from(names)));
        let screen_of = |label: &str| {
            chosen
                .get(label)
                .and_then(|id| screens.iter().position(|(screen, _)| screen == id))
                .map_or(0, |index| index as i32 + 1)
        };
        let row = |display: &DisplayInfo| DisplayData {
            screen: screen_of(&display.label),
            label: display.label.clone().into(),
            name: self.display_name(&display.label).into(),
            details: describe(display).into(),
            status: if display.on_trial {
                "Confirming…".into()
            } else {
                Default::default()
            },
            connected: display.connected,
        };
        let added: Vec<DisplayData> = self
            .displays
            .iter()
            .filter(|display| display.added)
            .map(row)
            .collect();
        let available: Vec<DisplayData> = self
            .displays
            .iter()
            .filter(|display| !display.added && display.connected)
            .map(row)
            .collect();
        ui.set_added_displays(ModelRc::new(VecModel::from(added)));
        // The status at the right of the top bar.
        let showing = self.displays.iter().filter(|d| d.has_output).count();
        ui.set_displays_showing(showing as i32);
        ui.set_available_displays(ModelRc::new(VecModel::from(available)));
        // The display blocks offer the added displays (ADR-0014).
        self.show_macro_displays();

        // A display on trial opens the confirmation dialog; when the trial
        // ends (kept, reverted or timed out), the dialog closes.
        let on_trial = self
            .displays
            .iter()
            .find(|display| display.on_trial)
            .map(|display| display.label.clone());
        match on_trial {
            Some(label) if self.trial.as_ref().map(|(trial, _)| trial) != Some(&label) => {
                self.trial = Some((label, std::time::Instant::now()));
                self.trial_timer.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(250),
                    || crate::with_controller(|controller| controller.tick_trial()),
                );
            }
            Some(_) => {}
            None => self.trial = None,
        }
        self.show_trial();
        self.show_preview();
    }

    /// Updates the sidebar preview: which display, and its image.
    fn show_preview(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let with_output: Vec<&DisplayInfo> = self
            .displays
            .iter()
            .filter(|display| display.has_output)
            .collect();
        if !with_output
            .iter()
            .any(|display| Some(&display.label) == self.preview_display.as_ref())
        {
            self.preview_display = with_output.first().map(|display| display.label.clone());
        }
        let Some(display) = with_output
            .into_iter()
            .find(|display| Some(&display.label) == self.preview_display.as_ref())
        else {
            ui.set_has_preview(false);
            ui.set_preview_message("Not showing on any display".into());
            ui.set_preview_label("No output".into());
            return;
        };
        ui.set_preview_label(self.display_name(&display.label).into());
        ui.set_preview_message(String::new().into());
        let (width, height) = (display.width.max(1), display.height.max(1));
        ui.set_preview_aspect(width as f32 / height as f32);

        self.preview_serial += 1;
        match self
            .live
            .visible_slide()
            .and_then(|index| self.presentation.slides_with_decks().nth(index))
        {
            Some((slide, deck)) => {
                let preview_height = (PREVIEW_WIDTH as u64 * height as u64 / width as u64).max(1);
                // What this display shows: with its screen, if it has one
                // (ADR-0010).
                let screen = self
                    .display_screens
                    .iter()
                    .find(|chosen| chosen.display == display.label);
                let slide = match (screen, self.live.visible_slide()) {
                    (Some(chosen), Some(index)) => {
                        let slides: Vec<Slide> = self.presentation.slides().cloned().collect();
                        chosen.screen.screen_view(&slides, index, deck.slide_size)
                    }
                    _ => Slide::clone(slide),
                };
                self.previews.request(previews::Job {
                    purpose: Purpose::OutputPreview {
                        serial: self.preview_serial,
                    },
                    slide,
                    slide_size: deck.slide_size,
                    caret_box: None,
                    width: PREVIEW_WIDTH,
                    height: preview_height as u32,
                });
            }
            // Black, cleared or nothing live: the box is simply black.
            None => ui.set_has_preview(false),
        }
    }

    fn set_connection(&self, state: ConnectionState, detail: &str) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_connection(state);
            ui.set_connection_detail(detail.into());
        }
    }
}

/// The details column in Settings → Displays.
fn describe(display: &DisplayInfo) -> String {
    if !display.connected {
        return "The output returns when it's plugged back in".to_string();
    }
    let mut details = format!("{}×{}", display.width, display.height);
    if let Some(hz) = display.refresh_hz {
        details.push_str(&format!(", {hz} Hz"));
    }
    if display.primary {
        details.push_str(", main display");
    }
    details
}

fn to_slint_image(image: &slide_render::RenderedSlide) -> slint::Image {
    let buffer = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &image.rgba,
        image.width,
        image.height,
    );
    slint::Image::from_rgba8_premultiplied(buffer)
}

fn show_error(title: &str, message: &str) {
    tracing::error!(%message, "{title}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(label: &str) -> DisplayInfo {
        DisplayInfo {
            label: label.into(),
            width: 1920,
            height: 1080,
            refresh_hz: Some(60),
            primary: false,
            connected: true,
            added: false,
            on_trial: false,
            has_output: false,
            capture: None,
        }
    }

    #[test]
    fn display_details() {
        assert_eq!(describe(&display("TV")), "1920×1080, 60 Hz");
        let main = DisplayInfo {
            primary: true,
            refresh_hz: None,
            ..display("Built-in")
        };
        assert_eq!(describe(&main), "1920×1080, main display");
        let gone = DisplayInfo {
            connected: false,
            ..display("Hall TV")
        };
        assert_eq!(
            describe(&gone),
            "The output returns when it's plugged back in"
        );
    }
}
