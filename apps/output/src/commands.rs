//! Commands that do a job and exit instead of showing slides, such as
//! `--list-displays`.
//!
//! They still run inside a winit event loop, because displays can only be
//! listed from one.

use crate::displays::{self, ConnectedDisplay};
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
pub struct ListDisplays;

impl ApplicationHandler for ListDisplays {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let connected = displays::connected(event_loop);
        if connected.is_empty() {
            println!("No displays found.");
        }
        for display in &connected {
            println!("{}", describe(display));
        }
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
