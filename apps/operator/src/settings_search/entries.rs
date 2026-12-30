//! Every setting the search finds: its name as Settings shows it, and
//! where it is. Each id is the `key` of the `Findable` around the setting
//! in `ui/settings/`, which a test checks.

/// A page of Settings, as `Navigation` jumps to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Configuration,
    Connections,
    Hotkeys,
}

impl Page {
    /// Its sections, in the sidebar's order.
    pub(crate) fn sections(self) -> &'static [&'static str] {
        match self {
            Page::Configuration => &[
                "Library",
                "Deck",
                "Timers",
                "User Interface",
                "Media",
                "Audio",
                "Saving",
                "Maintenance",
            ],
            Page::Connections => &["Displays", "Networking", "Mirroring", "Remote Controller"],
            Page::Hotkeys => &["Commands", "Macros"],
        }
    }

    /// Its name in the sidebar.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Page::Configuration => "Configuration",
            Page::Connections => "Connections",
            Page::Hotkeys => "Hotkeys",
        }
    }
}

/// A setting to find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Its `Findable`'s key.
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) page: Page,
    /// Its section's place in [`Page::sections`].
    pub(crate) section: usize,
}

impl Entry {
    /// Where it is, as the results show it ("Connections › Mirroring").
    pub(crate) fn place(&self) -> String {
        let section = self
            .page
            .sections()
            .get(self.section)
            .copied()
            .unwrap_or("");
        format!("{} › {section}", self.page.name())
    }
}

use Page::{Configuration, Connections, Hotkeys};

/// The settings, by page and section: id, name.
const SETTINGS: &[(Page, usize, &str, &str)] = &[
    (Configuration, 0, "library.folder", "Library folder"),
    (Configuration, 0, "library.import", "Import Library…"),
    (Configuration, 0, "library.export", "Export Library…"),
    (Configuration, 0, "library.clear", "Clear Library…"),
    (Configuration, 0, "library.categories", "Categories"),
    (Configuration, 0, "backups.every", "Back up"),
    (Configuration, 0, "backups.keep", "Keep the last backups"),
    (Configuration, 0, "backups.now", "Back Up Now"),
    (Configuration, 0, "backups.folder", "Backup folder"),
    (Configuration, 0, "backups.restore", "Restore Backup…"),
    (Configuration, 1, "deck.size", "Aspect ratio"),
    (Configuration, 1, "deck.ccli", "CCLI license #"),
    (Configuration, 1, "deck.transition", "Transition"),
    (
        Configuration,
        1,
        "deck.title-slide",
        "Start songs with a Title slide",
    ),
    (
        Configuration,
        1,
        "deck.powerpoint",
        "PowerPoint imports drawn by",
    ),
    (
        Configuration,
        1,
        "deck.custom-sizes",
        "Custom aspect ratios",
    ),
    (Configuration, 2, "timers.list", "Timers"),
    (Configuration, 3, "interface.theme", "Theme"),
    (Configuration, 3, "interface.macros", "Show macros as"),
    (Configuration, 3, "interface.props", "Show props as"),
    (Configuration, 4, "media.folders", "Media folders"),
    (Configuration, 4, "media.youversion", "YouVersion API key"),
    (
        Configuration,
        4,
        "media.translations",
        "Download Translation…",
    ),
    (
        Configuration,
        4,
        "media.convert",
        "Convert videos to H.264 MP4",
    ),
    (
        Configuration,
        4,
        "media.resolution",
        "Max imported video resolution",
    ),
    (Configuration, 4, "media.decoder", "Video decoder"),
    (Configuration, 5, "audio.output", "Audio Output"),
    (Configuration, 5, "audio.monitoring", "Audio Monitoring"),
    (Configuration, 6, "saving.autosave", "Autosave"),
    (
        Configuration,
        7,
        "maintenance.uninstall",
        "Uninstall OpenPresenter…",
    ),
    (Configuration, 7, "updates.check", "Check for updates"),
    (
        Configuration,
        7,
        "updates.install",
        "Automatically install updates",
    ),
    (
        Configuration,
        7,
        "updates.pre-releases",
        "Include pre-releases",
    ),
    (Configuration, 7, "updates.now", "Check Now"),
    (Configuration, 7, "developer.detailed", "Detailed logs"),
    (Configuration, 7, "developer.logs", "Open Logs Folder"),
    (
        Configuration,
        7,
        "developer.frame-times",
        "Show frame times on the displays",
    ),
    (Connections, 0, "displays.add", "Add display…"),
    (Connections, 1, "network.listen", "Listen on the network"),
    (Connections, 1, "network.port", "Port"),
    (Connections, 1, "web-remote.host", "Host Web Remote"),
    (
        Connections,
        1,
        "web-remote.updates",
        "Check for Web Remote updates on launch",
    ),
    (
        Connections,
        1,
        "web-remote.pre-releases",
        "Include Web Remote pre-releases",
    ),
    (Connections, 2, "mirroring.name", "Your name"),
    (Connections, 2, "mirroring.color", "Your color"),
    (Connections, 2, "mirroring.allow", "Allow mirroring"),
    (Connections, 2, "mirroring.new", "Allow new mirrors"),
    (
        Connections,
        2,
        "mirroring.live",
        "Allow mirrored users to control live slides",
    ),
    (
        Connections,
        2,
        "mirroring.require-password",
        "Require password for new mirrors",
    ),
    (Connections, 2, "mirroring.list", "Mirrors"),
    (Connections, 3, "remote.allow", "Allow Controller"),
    (Connections, 3, "remote.new", "Allow new devices"),
    (
        Connections,
        3,
        "remote.require-password",
        "Require password for new devices",
    ),
    (Connections, 3, "remote.list", "Devices"),
    (Hotkeys, 1, "hotkeys.macros", "Macro hotkeys"),
];

/// Every setting the search finds, the commands' keys too.
pub(crate) fn entries() -> Vec<Entry> {
    let settings = SETTINGS.iter().map(|&(page, section, id, name)| Entry {
        id: id.to_owned(),
        name: name.to_owned(),
        page,
        section,
    });
    let commands = crate::commands::list::COMMANDS.iter().map(|command| Entry {
        id: format!("command.{}", command.name),
        name: format!("{} key", command.name),
        page: Hotkeys,
        section: 0,
    });
    settings.chain(commands).collect()
}
