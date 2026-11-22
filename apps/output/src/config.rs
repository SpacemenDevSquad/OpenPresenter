//! `displays.toml`: which displays belong to which screen.
//!
//! A small, hand-editable TOML file in the OS's settings folder (see
//! ADR-0004):
//!
//! ```toml
//! version = 1
//!
//! [[screen]]
//! name = "Audience"
//! displays = ["SHARP DLP PJ", "LG TV"]
//! ```
//!
//! Displays are listed by label (see `displays`). A display belongs to at
//! most one screen.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

/// Name of the config file inside the settings folder.
pub const FILE_NAME: &str = "displays.toml";

/// The format version this build reads and writes.
pub const CURRENT_VERSION: u32 = 1;

/// The whole file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayConfig {
    /// Format version. Files from a newer version are refused, not misread.
    pub version: u32,
    /// Screens in the order they were created.
    #[serde(default, rename = "screen", skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<ScreenConfig>,
}

/// A named group of displays, such as "Audience".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenConfig {
    /// Screen name.
    pub name: String,
    /// Display labels.
    #[serde(default)]
    pub displays: Vec<String>,
}

impl Default for DisplayConfig {
    /// No screens: nothing is shown anywhere.
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            screens: Vec::new(),
        }
    }
}

impl DisplayConfig {
    /// Puts the display into `screen_name`, creating the screen if needed.
    /// The display leaves any other screen first. Screens left empty are
    /// removed.
    pub fn assign(&mut self, screen_name: &str, label: &str) {
        self.remove_everywhere(label);
        match self
            .screens
            .iter_mut()
            .find(|screen| screen.name == screen_name)
        {
            Some(screen) => screen.displays.push(label.to_string()),
            None => self.screens.push(ScreenConfig {
                name: screen_name.to_string(),
                displays: vec![label.to_string()],
            }),
        }
        self.remove_empty_screens();
    }

    /// Removes the display from every screen. Returns false if it wasn't
    /// assigned anywhere.
    pub fn unassign(&mut self, label: &str) -> bool {
        let removed = self.remove_everywhere(label);
        self.remove_empty_screens();
        removed
    }

    /// The screen a display belongs to, if any.
    pub fn screen_of(&self, label: &str) -> Option<&str> {
        self.screens
            .iter()
            .find(|screen| screen.displays.iter().any(|display| display == label))
            .map(|screen| screen.name.as_str())
    }

    /// Every assigned display label, once each, in file order.
    pub fn assigned_labels(&self) -> Vec<String> {
        let mut labels: Vec<String> = Vec::new();
        for label in self.screens.iter().flat_map(|screen| &screen.displays) {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
        labels
    }

    fn remove_everywhere(&mut self, label: &str) -> bool {
        let mut removed = false;
        for screen in &mut self.screens {
            let before = screen.displays.len();
            screen.displays.retain(|display| display != label);
            removed |= screen.displays.len() != before;
        }
        removed
    }

    fn remove_empty_screens(&mut self) {
        self.screens.retain(|screen| !screen.displays.is_empty());
    }
}

/// Problems reading or writing the config file.
#[derive(Debug)]
pub enum ConfigError {
    /// The OS settings folder couldn't be determined (for example `HOME`
    /// isn't set).
    NoSettingsFolder,
    /// The file exists but couldn't be read.
    Read(PathBuf, std::io::Error),
    /// The file isn't valid (bad TOML, unknown field, wrong type).
    Parse(PathBuf, toml::de::Error),
    /// The file was written by a newer OpenPresenter.
    NewerVersion(PathBuf, u32),
    /// The file couldn't be written.
    Write(PathBuf, std::io::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSettingsFolder => {
                write!(
                    formatter,
                    "could not find the settings folder (is HOME set?)"
                )
            }
            Self::Read(path, error) => {
                write!(formatter, "could not read {}: {error}", path.display())
            }
            Self::Parse(path, error) => {
                write!(formatter, "{} is not valid: {error}", path.display())
            }
            Self::NewerVersion(path, version) => write!(
                formatter,
                "{} has format version {version}, but this OpenPresenter only understands \
                 version {CURRENT_VERSION}. Update OpenPresenter or remove the file",
                path.display()
            ),
            Self::Write(path, error) => {
                write!(formatter, "could not save {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Where `displays.toml` lives on this OS.
pub fn config_path() -> Result<PathBuf, ConfigError> {
    settings_folder()
        .map(|folder| folder.join(FILE_NAME))
        .ok_or(ConfigError::NoSettingsFolder)
}

#[cfg(target_os = "macos")]
fn settings_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Application Support/OpenPresenter"))
}

#[cfg(target_os = "windows")]
fn settings_folder() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join("OpenPresenter"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn settings_folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_CONFIG_HOME if set and absolute, else
    // ~/.config.
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("openpresenter"))
}

/// Reads the config. A missing file means nothing is assigned yet.
pub fn load(path: &Path) -> Result<DisplayConfig, ConfigError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(DisplayConfig::default());
        }
        Err(error) => return Err(ConfigError::Read(path.to_path_buf(), error)),
    };
    parse(&text, path)
}

fn parse(text: &str, path: &Path) -> Result<DisplayConfig, ConfigError> {
    // Check the version first, so a newer file gets a clear message
    // instead of an "unknown field" error.
    #[derive(Deserialize)]
    struct VersionOnly {
        version: Option<u32>,
    }
    let version = toml::from_str::<VersionOnly>(text)
        .map_err(|error| ConfigError::Parse(path.to_path_buf(), error))?
        .version;
    if let Some(version) = version
        && version > CURRENT_VERSION
    {
        return Err(ConfigError::NewerVersion(path.to_path_buf(), version));
    }
    toml::from_str(text).map_err(|error| ConfigError::Parse(path.to_path_buf(), error))
}

/// Writes the config, creating its folder if needed. Writes a temporary
/// file and renames it over the old one, so a crash never leaves half a
/// file.
pub fn save(path: &Path, config: &DisplayConfig) -> Result<(), ConfigError> {
    let write_error = |error| ConfigError::Write(path.to_path_buf(), error);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(write_error)?;
    }
    let text = format!(
        "# OpenPresenter display assignments. Edit by hand or use\n\
         # `openpresenter-output --assign <screen> <display>`.\n\n{}",
        toml::to_string(config).map_err(|error| write_error(std::io::Error::other(error)))?
    );
    let temporary = path.with_extension("toml.tmp");
    std::fs::write(&temporary, text).map_err(write_error)?;
    std::fs::rename(&temporary, path).map_err(write_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "openpresenter-config-test-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn missing_file_means_nothing_is_assigned() {
        let path = temporary_folder("missing").join(FILE_NAME);
        assert_eq!(load(&path).expect("loads"), DisplayConfig::default());
        assert!(DisplayConfig::default().assigned_labels().is_empty());
    }

    #[test]
    fn save_then_load_round_trips_and_creates_the_folder() {
        let folder = temporary_folder("round-trip");
        let path = folder.join("nested").join(FILE_NAME);
        let mut config = DisplayConfig::default();
        config.assign("Audience", "SHARP DLP PJ");
        config.assign("Audience", "LG TV");
        config.assign("Stage", "Built-in Retina Display");

        save(&path, &config).expect("saves");
        assert_eq!(load(&path).expect("loads"), config);
        assert!(!path.with_extension("toml.tmp").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn reads_the_documented_format() {
        let config = parse(
            "version = 1\n\n[[screen]]\nname = \"Audience\"\n\
             displays = [\"SHARP DLP PJ\", \"LG TV\"]\n",
            Path::new("displays.toml"),
        )
        .expect("parses");
        assert_eq!(config.screen_of("LG TV"), Some("Audience"));
        assert_eq!(config.assigned_labels(), ["SHARP DLP PJ", "LG TV"]);
    }

    #[test]
    fn newer_versions_are_refused() {
        let error = parse(
            "version = 2\nnew_thing = true\n",
            Path::new("displays.toml"),
        )
        .expect_err("refused");
        assert!(matches!(error, ConfigError::NewerVersion(_, 2)), "{error}");
    }

    #[test]
    fn typos_are_reported_not_ignored() {
        let error = parse(
            "version = 1\n[[screen]]\nname = \"A\"\ndisplay = [\"X\"]\n",
            Path::new("displays.toml"),
        )
        .expect_err("refused");
        assert!(matches!(error, ConfigError::Parse(..)), "{error}");
    }

    #[test]
    fn assigning_moves_a_display_between_screens() {
        let mut config = DisplayConfig::default();
        config.assign("Audience", "LG TV");
        config.assign("Stage", "LG TV");
        assert_eq!(config.screen_of("LG TV"), Some("Stage"));
        assert_eq!(
            config.screens.len(),
            1,
            "the empty Audience screen is removed"
        );
    }

    #[test]
    fn unassigning_removes_the_display_everywhere() {
        let mut config = DisplayConfig::default();
        config.assign("Audience", "LG TV");
        assert!(config.unassign("LG TV"));
        assert!(!config.unassign("LG TV"));
        assert_eq!(config, DisplayConfig::default());
    }

    #[test]
    fn hand_edited_duplicates_are_listed_once() {
        let config = DisplayConfig {
            version: 1,
            screens: vec![
                ScreenConfig {
                    name: "A".into(),
                    displays: vec!["X".into(), "Y".into()],
                },
                ScreenConfig {
                    name: "B".into(),
                    displays: vec!["X".into()],
                },
            ],
        };
        assert_eq!(config.assigned_labels(), ["X", "Y"]);
    }

    #[test]
    fn settings_path_ends_with_the_file_name() {
        // Every CI runner has HOME (or APPDATA on Windows) set.
        let path = config_path().expect("settings folder");
        assert!(path.ends_with(FILE_NAME), "{}", path.display());
    }
}
