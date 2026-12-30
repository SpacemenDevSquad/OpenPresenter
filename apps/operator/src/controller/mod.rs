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

mod downloads;
mod editor;
pub(crate) mod files;
mod history;
mod library;
mod macros;
pub(crate) mod media;
pub(crate) mod mirroring;
pub(crate) mod networking;
pub(crate) mod output;
pub(crate) mod overlays;
pub(crate) mod playlist;
pub(crate) mod quick_timers;
pub(crate) mod settings;
mod shared;
pub(crate) mod show;
mod toasts;
pub(crate) mod window;

use crate::connection::Link;
pub use crate::controller::editor::colors::ColorTarget;
pub use crate::controller::editor::layers::Reorder;
pub use crate::controller::editor::text_effects::TextNumber;
pub use crate::controller::playlist::list::SlideAction;
pub(crate) use crate::controller::settings::backups::FIRST_BACKUP_DELAY;
pub(crate) use crate::controller::settings::updates::DELAY_AFTER_START as UPDATE_CHECK_DELAY;
pub(crate) use crate::controller::shared::{
    start, stop, try_with_controller, with_controller, with_controller_later,
};
use crate::previews::Previews;
use crate::ui::{AppWindow, SlideData};
use model::{Item, LibraryDeck, Presentation};
use protocol::{DisplayInfo, LiveState};
use slint::{ComponentHandle, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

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
    /// How each display is split into outputs, by label, as read
    /// (ADR-0003).
    display_splits: std::cell::RefCell<std::collections::HashMap<String, model::DisplaySplit>>,
    /// The display edit dialog's outputs while it is open.
    display_edit: Option<output::display_edit::DisplayEdit>,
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
    /// Fonts already said to be left out of saved files (ADR-0002), so
    /// each is said once per run.
    fonts_left_out: std::collections::HashSet<String>,
    /// Updates the trial countdown while a display is on trial.
    trial_timer: slint::Timer,
    /// Updates found, ignored, downloading or ready this session (ADR-0018).
    update_state: crate::controller::settings::updates::state::UpdateState,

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
    dialog: Option<library::dialogs::Pending>,
    /// Decks waiting to be added to the library.
    adding: Option<library::adding::AddQueue>,
    /// Moving the library, restoring it or backing it up (ADR-0004).
    library_work: library::changing::LibraryWork,
    /// Automatic backups (ADR-0004).
    backups: settings::backups::BackupState,
    /// The slide editor (Edit tab).
    editor: editor::state::EditorState,
    /// Videos being converted in the background (ADR-0011).
    conversions: crate::controller::media::videos::converting::Conversions,
    /// The network server and the remotes connected to it (ADR-0023).
    network: networking::NetworkState,
    /// Other OpenPresenters editing this one's playlist, or the one this
    /// mirrors (ADR-0024).
    mirroring: mirroring::MirroringState,
    /// Short news in the corner of the window.
    toasts: toasts::Toasts,
    /// Bible translations: the list offered and the downloads (ADR-0022).
    scripture: crate::controller::media::scripture::Scripture,
    /// The Bible Verses dialog while it is open (ADR-0022).
    verses: library::verses::dialog::VersesDialog,
    /// Saves the playlist every few seconds (ADR-0004).
    autosave_timer: slint::Timer,
    /// An autosave is being written.
    autosaving: bool,
    /// The Reflow tab (ADR-0006).
    reflow: crate::controller::playlist::reflow::ReflowState,
    /// The props on screen, as the output engine reports them (ADR-0014).
    props_on_screen: Vec<protocol::PropShown>,
    /// Where the live slide's only video or sound is, as the output engine
    /// reports it.
    live_playback: Option<protocol::Playback>,
    /// The live video was playing when Show's bar was pressed: it plays on
    /// when the bar is let go.
    resume_after_scrub: bool,
    /// Add Element's list of what is already in OpenPresenter.
    stored_choices: editor::stored_media::StoredChoices,
    /// The props the quick menu lists.
    props: crate::controller::overlays::props::PropsState,
    /// The Macros tab's block canvas (ADR-0014).
    macros: macros::state::MacrosState,
    /// The Show tab's Timers.
    quick_timers: quick_timers::QuickTimersState,
    /// Each command's chosen key (ADR-0015), in the order of
    /// `crate::commands::COMMANDS`.
    command_choices: Vec<crate::commands::Choice>,
    /// Settings → Audio's dropdowns as last shown (ADR-0012).
    audio_choices: crate::controller::media::audio::AudioChoices,
    /// The open Playback window (ADR-0011).
    playback: Option<crate::controller::media::playback::session::PlaybackSession>,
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
    designs: crate::controller::overlays::designs::state::DesignsState,
    /// Undo history of the playlist.
    presentation_history: history::History<Presentation>,
    /// Undo history of the opened library deck.
    deck_history: history::History<LibraryDeck>,
    /// What was last copied (a slide or an element).
    clipboard: Option<crate::controller::show::slides::clipboard::Clipboard>,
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
    /// The live slide's tag, so its actions run only when a different
    /// slide goes live (ADR-0005).
    live_slide_tag: Option<u64>,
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
    /// The slides the New Label pop-out is for, and the color chosen so
    /// far.
    label_edit: Option<(Vec<usize>, model::Color)>,
    /// The labels set last, newest first (see `show/recent_labels.rs`).
    recent_labels: Vec<model::SlideLabel>,
    /// Saves them a moment after a color changed.
    recent_labels_timer: slint::Timer,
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
            display_splits: Default::default(),
            display_edit: None,
            preview_display: None,
            preview_serial: 0,
            connected_before: false,
            file_to_open: None,
            slide_models: Vec::new(),
            trial: None,
            fonts_left_out: std::collections::HashSet::new(),
            trial_timer: slint::Timer::default(),
            update_state: crate::controller::settings::updates::state::UpdateState::default(),
            shown_items: Vec::new(),
            database: database::library_path()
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
            library_work: library::changing::LibraryWork::default(),
            backups: settings::backups::BackupState::default(),
            editor: editor::state::EditorState::default(),
            display_screens: Vec::new(),
            conversions: crate::controller::media::videos::converting::Conversions::default(),
            network: networking::NetworkState::default(),
            mirroring: mirroring::MirroringState::default(),
            toasts: toasts::Toasts::default(),
            scripture: crate::controller::media::scripture::Scripture::default(),
            verses: library::verses::dialog::VersesDialog::default(),
            playback: None,
            audio_choices: crate::controller::media::audio::AudioChoices::default(),
            reflow: crate::controller::playlist::reflow::ReflowState::default(),
            props_on_screen: Vec::new(),
            live_playback: None,
            resume_after_scrub: false,
            stored_choices: editor::stored_media::StoredChoices::default(),
            props: crate::controller::overlays::props::PropsState::default(),
            macros: macros::state::MacrosState::default(),
            quick_timers: quick_timers::QuickTimersState::default(),
            command_choices: Vec::new(),
            autosave_timer: slint::Timer::default(),
            autosaving: false,
            playback_serial: 0,
            powerpoint_import: None,
            import_preview: 0,
            designs: crate::controller::overlays::designs::state::DesignsState::default(),
            presentation_history: history::History::default(),
            deck_history: history::History::default(),
            clipboard: None,
            playlist_selected: None,
            import_name: None,
            follow_live: false,
            live_slide_tag: None,
            divider_edit: None,
            slide_selection: Vec::new(),
            selection_anchor: None,
            selection_source: None,
            label_edit: None,
            recent_labels: Vec::new(),
            recent_labels_timer: slint::Timer::default(),
        };
        controller.attach_editor();
        controller.attach_designs();
        controller.restart_autosave();
        controller.show_recent_files();
        controller.load_recent_labels();
        // The Show tab shows the pinned macros (ADR-0014).
        controller.load_macros();
        // The command keys, before any key is pressed (ADR-0015).
        controller.load_commands();
        controller
    }
}

#[cfg(test)]
#[path = "../../tests/unit/controller.rs"]
mod tests;
