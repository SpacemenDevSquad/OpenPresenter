//! Connected displays and the labels used to refer to them.
//!
//! A display's **label** is its name, made unique: if several connected
//! displays share a name, the first keeps it and the others become
//! `Name #2`, `Name #3`, in the order the OS lists them. Labels are what the
//! config file and the protocol use (see ADR-0003).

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
}
