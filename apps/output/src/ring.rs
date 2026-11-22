//! The red ring that shows which display is being chosen (ADR-0007).
//!
//! While the operator's "Add display" list hovers over a display, the
//! output engine draws a red ring along that display's edges: four thin,
//! borderless windows, one per edge, that let mouse clicks through. Only the
//! edges are covered, so hovering over the operator's own screen doesn't
//! hide anything.
//!
//! On Wayland, apps can't place windows, so there is no ring there.

use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes, WindowLevel};

/// The ring's colour (premultiplied RGBA): the same red as the operator's
/// LIVE marker.
pub const COLOR: [u8; 4] = [0xD9, 0x36, 0x36, 0xFF];

/// Thickness of the ring, in logical pixels (points on macOS).
const THICKNESS: f64 = 10.0;

/// One side of a display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Top edge.
    Top,
    /// Bottom edge.
    Bottom,
    /// Left edge.
    Left,
    /// Right edge.
    Right,
}

/// All four edges.
pub const EDGES: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

/// Whether this platform can place the ring's windows.
pub fn supported(event_loop: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        if event_loop.is_wayland() {
            return false;
        }
    }
    let _ = event_loop;
    true
}

/// Pixel rectangle (x, y, width, height) of a strip `thickness` pixels wide
/// along `edge` of a display at `position` with `size`.
pub fn edge_rect(
    edge: Edge,
    position: (i32, i32),
    size: (u32, u32),
    thickness: u32,
) -> (i32, i32, u32, u32) {
    let (x, y) = position;
    let (width, height) = size;
    let thickness = thickness.min(width).min(height);
    match edge {
        Edge::Top => (x, y, width, thickness),
        Edge::Bottom => (x, y + (height - thickness) as i32, width, thickness),
        Edge::Left => (x, y, thickness, height),
        Edge::Right => (x + (width - thickness) as i32, y, thickness, height),
    }
}

/// Window settings for one strip of the ring. Hidden until placed.
pub fn window_attributes(monitor: &MonitorHandle, edge: Edge) -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title("OpenPresenter display highlight")
        .with_decorations(false)
        .with_resizable(false)
        .with_visible(false)
        .with_active(false)
        .with_window_level(WindowLevel::AlwaysOnTop);
    if cfg!(target_os = "macos") {
        // Placed by `macos::cover_display_edge`.
        return attributes;
    }
    let thickness = (THICKNESS * monitor.scale_factor()).round().max(1.0) as u32;
    let position = monitor.position();
    let size = monitor.size();
    let (x, y, width, height) = edge_rect(
        edge,
        (position.x, position.y),
        (size.width, size.height),
        thickness,
    );
    attributes
        .with_position(winit::dpi::PhysicalPosition::new(x, y))
        .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
}

/// Puts a strip window in place and shows it. Mouse clicks pass through it.
pub fn place(window: &Window, monitor: &MonitorHandle, edge: Edge) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    crate::macos::cover_display_edge(window, monitor, edge, THICKNESS)?;
    #[cfg(not(target_os = "macos"))]
    let _ = (monitor, edge);
    if let Err(error) = window.set_cursor_hittest(false) {
        tracing::debug!(%error, "ring window may catch mouse clicks");
    }
    window.set_visible(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_hug_each_edge() {
        let position = (-1024, 0);
        let size = (1024, 768);
        assert_eq!(
            edge_rect(Edge::Top, position, size, 10),
            (-1024, 0, 1024, 10)
        );
        assert_eq!(
            edge_rect(Edge::Bottom, position, size, 10),
            (-1024, 758, 1024, 10)
        );
        assert_eq!(
            edge_rect(Edge::Left, position, size, 10),
            (-1024, 0, 10, 768)
        );
        assert_eq!(
            edge_rect(Edge::Right, position, size, 10),
            (-10, 0, 10, 768)
        );
    }

    #[test]
    fn a_tiny_display_is_not_overrun() {
        assert_eq!(edge_rect(Edge::Right, (0, 0), (4, 4), 10), (0, 0, 4, 4));
    }
}
