//! Commands that do a job and exit instead of showing slides:
//! `--list-displays`, `--assign` and `--unassign`.
//!
//! They still run inside a winit event loop, because displays can only be
//! listed from one.

use crate::config;
use crate::displays::{self, ConnectedDisplay, DisplaySpec};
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

/// A command that does its job and exits.
#[derive(Debug, Clone)]
pub enum Job {
    /// `--list-displays`
    ListDisplays,
    /// `--assign <screen> <display>`
    Assign {
        /// Screen name.
        screen: String,
        /// Display to add.
        display: DisplaySpec,
    },
    /// `--unassign <display>`
    Unassign {
        /// Display to remove.
        display: DisplaySpec,
    },
}

/// Event-loop handler that runs one [`Job`] and exits.
pub struct RunJob {
    job: Job,
    /// What happened, once the event loop has run.
    pub result: anyhow::Result<()>,
}

impl RunJob {
    /// Prepares `job`. It runs once the event loop starts.
    pub fn new(job: Job) -> Self {
        Self {
            job,
            result: Ok(()),
        }
    }

    fn run(&self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let connected = displays::connected(event_loop);
        let path = config::config_path()?;
        match &self.job {
            Job::ListDisplays => list_displays(&connected, &path),
            Job::Assign { screen, display } => {
                let label = display.resolve(&connected)?;
                let mut assignments = config::load(&path)?;
                assignments.assign(screen, &label);
                config::save(&path, &assignments)?;
                println!("Display \"{label}\" is now on screen \"{screen}\".");
                if !connected.iter().any(|display| display.label == label) {
                    println!("It isn't connected right now; it will be used when it is.");
                }
                println!("Saved to {}", path.display());
                Ok(())
            }
            Job::Unassign { display } => {
                let label = display.resolve(&connected)?;
                let mut assignments = config::load(&path)?;
                let screen = assignments.screen_of(&label).map(str::to_string);
                if assignments.unassign(&label) {
                    config::save(&path, &assignments)?;
                    let screen = screen.unwrap_or_default();
                    println!("Display \"{label}\" removed from screen \"{screen}\".");
                    println!("Saved to {}", path.display());
                } else {
                    println!("Display \"{label}\" wasn't on any screen. Nothing changed.");
                }
                Ok(())
            }
        }
    }
}

impl ApplicationHandler for RunJob {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.result = self.run(event_loop);
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// Prints the connected displays with their screens, then any assigned
/// displays that aren't connected. The display list is printed even if the
/// config file can't be read.
fn list_displays(connected: &[ConnectedDisplay], path: &Path) -> anyhow::Result<()> {
    let loaded = config::load(path);
    let assignments = loaded.as_ref().ok();
    if connected.is_empty() {
        println!("No displays found.");
    }
    for display in connected {
        let screen = match assignments.map(|config| config.screen_of(&display.label)) {
            Some(Some(screen)) => format!("  -> screen \"{screen}\""),
            Some(None) => "  (not assigned)".to_string(),
            None => String::new(),
        };
        println!("{}{screen}", describe(display));
    }
    if let Some(assignments) = assignments {
        let missing: Vec<String> = assignments
            .assigned_labels()
            .into_iter()
            .filter(|label| !connected.iter().any(|display| &display.label == label))
            .collect();
        if !missing.is_empty() {
            println!("\nAssigned but not connected:");
            for label in missing {
                let screen = assignments.screen_of(&label).unwrap_or_default();
                println!("   {label}  -> screen \"{screen}\"");
            }
        }
        println!("\nAssignments are saved in {}", path.display());
    }
    loaded.map(|_| ()).map_err(Into::into)
}
