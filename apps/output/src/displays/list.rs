//! `--list-displays`: prints the displays and exits, for troubleshooting.
//! Display assignment itself happens in the operator (ADR-0001).
//!
//! They still run inside a winit event loop, because displays can only be
//! listed from one.

use crate::displays::connected::{self, ConnectedDisplay};
use std::path::Path;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

/// One line describing a display, as printed by `--list-displays`.
pub fn describe(display: &ConnectedDisplay) -> String {
    let geometry = display.geometry();
    let refresh = display
        .monitor
        .refresh_rate_millihertz()
        .map(|millihertz| format!(", {} Hz", (millihertz + 500) / 1000))
        .unwrap_or_default();
    let primary = if display.primary { "  [primary]" } else { "" };
    format!(
        "{}: {}  {}x{} at ({}, {}){refresh}{primary}",
        display.index, display.label, geometry.width, geometry.height, geometry.x, geometry.y
    )
}

/// Event-loop handler for `--list-displays`: prints and exits.
pub struct ListDisplays {
    /// What happened, once the event loop has run.
    pub result: anyhow::Result<()>,
}

impl ListDisplays {
    /// Prepares the listing. It runs once the event loop starts.
    pub fn new() -> Self {
        Self { result: Ok(()) }
    }
}

impl ApplicationHandler for ListDisplays {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let connected = connected::connected(event_loop);
        self.result = database::default_path()
            .map_err(Into::into)
            .and_then(|path| list_displays(&connected, &path));
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// Prints the connected displays with their screens, then any added
/// displays that aren't connected. The display list is printed even if the
/// database can't be read.
fn list_displays(connected: &[ConnectedDisplay], path: &Path) -> anyhow::Result<()> {
    let loaded = database::Database::open(path).and_then(|database| database.display_setup());
    let setup = loaded.as_ref().ok();
    if connected.is_empty() {
        println!("No displays found.");
    }
    for display in connected {
        let screen = match setup.map(|setup| setup.screen_of(&display.label)) {
            Some(Some(screen)) => format!("  -> screen \"{screen}\""),
            Some(None) => "  (not added)".to_string(),
            None => String::new(),
        };
        println!("{}{screen}", describe(display));
    }
    if let Some(setup) = setup {
        let missing: Vec<String> = setup
            .labels()
            .into_iter()
            .filter(|label| !connected.iter().any(|display| &display.label == label))
            .collect();
        if !missing.is_empty() {
            println!("\nAdded but not connected:");
            for label in missing {
                let screen = setup.screen_of(&label).unwrap_or_default();
                println!("   {label}  -> screen \"{screen}\"");
            }
        }
        println!("\nThe display setup is saved in {}", path.display());
    }
    loaded.map(|_| ()).map_err(Into::into)
}
