//! Connected displays and the labels used to refer to them.
//!
//! A display's **label** is its name, made unique: if several connected
//! displays share a name, the first keeps it and the others become
//! `Name #2`, `Name #3`, in the order the OS lists them. Labels are what the
//! config file and the command line use (see ADR-0004).

use std::fmt;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

/// A display that is connected right now.
#[derive(Debug, Clone)]
pub struct ConnectedDisplay {
    /// Position in the OS's display list, as printed by `--list-displays`.
    pub index: usize,
    /// Unique name used in the config file and on the command line.
    pub label: String,
    /// True for the OS's main display, when the OS has one.
    pub primary: bool,
    /// winit's handle, used to open a window on this display.
    pub monitor: MonitorHandle,
}

impl ConnectedDisplay {
    /// Position and size in physical pixels. A change means an open window
    /// on this display must be recreated.
    pub fn geometry(&self) -> Geometry {
        let position = self.monitor.position();
        let size = self.monitor.size();
        Geometry {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        }
    }
}

/// Where a display is and how big it is, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// Lists the connected displays with their labels. Must be called on the
/// main thread (macOS reads display names there).
pub fn connected(event_loop: &ActiveEventLoop) -> Vec<ConnectedDisplay> {
    let primary = event_loop.primary_monitor();
    let monitors: Vec<MonitorHandle> = event_loop.available_monitors().collect();
    let names: Vec<String> = monitors.iter().map(display_name).collect();
    make_labels(&names)
        .into_iter()
        .zip(monitors)
        .enumerate()
        .map(|(index, (label, monitor))| ConnectedDisplay {
            index,
            label,
            primary: primary.as_ref() == Some(&monitor),
            monitor,
        })
        .collect()
}

/// The best human-readable name for a display.
fn display_name(monitor: &MonitorHandle) -> String {
    #[cfg(target_os = "macos")]
    if let Some(name) = crate::macos::display_name(monitor) {
        return name;
    }
    monitor
        .name()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Unknown display".to_string())
}

/// Turns display names into unique labels: repeats of a name get ` #2`,
/// ` #3`… in order.
pub fn make_labels(names: &[String]) -> Vec<String> {
    let mut labels = Vec::with_capacity(names.len());
    for (position, name) in names.iter().enumerate() {
        let earlier = names[..position]
            .iter()
            .filter(|other| *other == name)
            .count();
        labels.push(if earlier == 0 {
            name.clone()
        } else {
            format!("{name} #{}", earlier + 1)
        });
    }
    labels
}

/// How the user picked a display: by its number in `--list-displays`, or by
/// its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplaySpec {
    /// Number from `--list-displays`. Only meaningful while connected.
    Index(usize),
    /// Display label.
    Label(String),
}

impl DisplaySpec {
    /// A value made only of digits is a number; anything else is a label.
    pub fn parse(text: &str) -> Self {
        match text.parse() {
            Ok(index) if text.chars().all(|character| character.is_ascii_digit()) => {
                Self::Index(index)
            }
            _ => Self::Label(text.to_string()),
        }
    }

    /// Turns this into a label, using the connected displays to look up
    /// numbers. A label is accepted even if that display isn't connected
    /// now, so it can be set up ahead of time.
    pub fn resolve(&self, connected: &[ConnectedDisplay]) -> Result<String, DisplayNotFound> {
        match self {
            Self::Index(index) => connected
                .iter()
                .find(|display| display.index == *index)
                .map(|display| display.label.clone())
                .ok_or(DisplayNotFound {
                    index: *index,
                    connected: connected.len(),
                }),
            Self::Label(label) => Ok(label.clone()),
        }
    }
}

impl fmt::Display for DisplaySpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(index) => write!(formatter, "{index}"),
            Self::Label(label) => write!(formatter, "{label}"),
        }
    }
}

/// A display number that doesn't match any connected display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayNotFound {
    /// The number asked for.
    pub index: usize,
    /// How many displays are connected.
    pub connected: usize,
}

impl fmt::Display for DisplayNotFound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "display {} not found: {} display(s) connected. Run with --list-displays to see them",
            self.index, self.connected
        )
    }
}

impl std::error::Error for DisplayNotFound {}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn unique_names_are_kept() {
        assert_eq!(
            make_labels(&names(&["Built-in Retina Display", "EPSON PJ"])),
            ["Built-in Retina Display", "EPSON PJ"]
        );
    }

    #[test]
    fn repeated_names_are_numbered_in_order() {
        assert_eq!(
            make_labels(&names(&["LG TV", "EPSON PJ", "LG TV", "LG TV"])),
            ["LG TV", "EPSON PJ", "LG TV #2", "LG TV #3"]
        );
    }

    #[test]
    fn digits_are_numbers_and_anything_else_is_a_label() {
        assert_eq!(DisplaySpec::parse("1"), DisplaySpec::Index(1));
        assert_eq!(DisplaySpec::parse("12"), DisplaySpec::Index(12));
        assert_eq!(
            DisplaySpec::parse("EPSON PJ"),
            DisplaySpec::Label("EPSON PJ".into())
        );
        assert_eq!(DisplaySpec::parse("+1"), DisplaySpec::Label("+1".into()));
        assert_eq!(DisplaySpec::parse(""), DisplaySpec::Label(String::new()));
    }

    #[test]
    fn labels_resolve_even_when_not_connected() {
        assert_eq!(
            DisplaySpec::Label("Hall TV".into()).resolve(&[]),
            Ok("Hall TV".to_string())
        );
    }

    #[test]
    fn unknown_numbers_are_an_error() {
        assert_eq!(
            DisplaySpec::Index(3).resolve(&[]),
            Err(DisplayNotFound {
                index: 3,
                connected: 0
            })
        );
    }
}
