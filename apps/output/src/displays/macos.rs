//! macOS: cover a display with a plain window raised above the menu bar.
//!
//! winit's fullscreen on macOS is the system's own fullscreen mode (a
//! separate Space). macOS then decides whether the menu bar and title bar
//! appear on top, depending on user settings and which app is frontmost.
//! On a projector that is not acceptable, so on macOS the output window is
//! a borderless window sized to the display and raised above the menu bar,
//! the way presentation apps do it. See ADR-0003.
//!
//! It also reads displays' real names (winit only offers a model number).
//!
//! This is the only module in the output engine that uses `unsafe`.

// Needed to turn winit's raw view pointer into an AppKit reference.
#![allow(unsafe_code)]

use anyhow::{Context, bail};
use objc2_app_kit::{NSMainMenuWindowLevel, NSScreen, NSView, NSWindowCollectionBehavior};
use winit::monitor::MonitorHandle;
use winit::platform::macos::MonitorHandleExtMacOS;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// The display's name as shown in System Settings, for example "Built-in
/// Retina Display". `None` if macOS no longer lists the display.
///
/// Must be called on the main thread.
pub fn display_name(monitor: &MonitorHandle) -> Option<String> {
    let screen = ns_screen(monitor)?;
    // SAFETY: a plain getter, available since macOS 10.15, our oldest (ADR-0017). objc2
    // marks it `unsafe` only because the binding hasn't been audited.
    let name = unsafe { screen.localizedName() };
    Some(name.to_string())
}

/// AppKit's screen object for `monitor`, or `None` if it's not connected.
///
/// The reference is only valid until the main thread next handles events,
/// so it must not be stored. Must be called on the main thread.
fn ns_screen(monitor: &MonitorHandle) -> Option<&NSScreen> {
    let screen = monitor.ns_screen()?;
    // SAFETY: winit found this NSScreen in AppKit's own screen list, which
    // keeps it alive while the display is connected. Display changes are
    // processed on the main thread, where we are, so it can't be released
    // while the caller uses it, as long as it isn't kept past this event.
    unsafe { screen.cast::<NSScreen>().as_ref() }
}

/// The display's place in AppKit's screen list: what `avfvideosrc`'s
/// screen capture counts by (ADR-0013). `None` if AppKit no longer lists
/// it, or not on the main thread.
pub fn screen_index(monitor: &MonitorHandle) -> Option<usize> {
    let wanted = monitor.ns_screen()?;
    let main_thread = objc2_foundation::MainThreadMarker::new()?;
    let screens = NSScreen::screens(main_thread);
    screens.iter().position(|screen| {
        std::ptr::eq(
            std::ptr::from_ref::<NSScreen>(screen).cast::<std::ffi::c_void>(),
            wanted.cast_const(),
        )
    })
}

/// Raises `window` above the menu bar and Dock, keeps it on its display
/// across Space switches, and sizes it to exactly cover `monitor`.
///
/// The frame comes straight from AppKit's screen for `monitor`, not from
/// winit's display position: on macOS winit reports positions in points but
/// treats them as pixels, which put windows for displays to the right of a
/// Retina screen on the wrong display. The window must be borderless. Must
/// be called on the main thread (winit creates windows there).
pub fn cover_display(window: &Window, monitor: &MonitorHandle) -> anyhow::Result<()> {
    cover(window, monitor, None)
}

/// Like [`cover_display`], but covers only a strip `thickness` points wide
/// along one edge of `area` of the display, above its output window. Used
/// for the red ring that shows which display or output is being chosen
/// (ADR-0003).
pub fn cover_display_edge(
    window: &Window,
    monitor: &MonitorHandle,
    edge: crate::displays::ring::Edge,
    thickness: f64,
    area: crate::displays::ring::Area,
) -> anyhow::Result<()> {
    cover(window, monitor, Some((edge, thickness, area)))
}

fn cover(
    window: &Window,
    monitor: &MonitorHandle,
    strip: Option<(
        crate::displays::ring::Edge,
        f64,
        crate::displays::ring::Area,
    )>,
) -> anyhow::Result<()> {
    let RawWindowHandle::AppKit(handle) = window
        .window_handle()
        .context("could not get the window handle")?
        .as_raw()
    else {
        bail!("the output window is not an AppKit window");
    };
    // SAFETY: winit guarantees `ns_view` points to the window's live NSView
    // for as long as `window` exists, and the reference does not outlive this
    // function. We are on the main thread, where AppKit objects may be used.
    let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let ns_window = view.window().context("the output view has no window")?;

    // Just above the menu bar (and therefore the Dock). Higher levels, such as
    // the screen-saver level, would also cover system alerts for no benefit.
    // The ring's strips one higher still, so they show over the output
    // window on their display, whatever it shows.
    let level = if strip.is_some() { 2 } else { 1 };
    ns_window.setLevel(NSMainMenuWindowLevel + level);
    // SAFETY: a plain property setter with valid flag values. objc2 marks it
    // `unsafe` only because the binding has not been individually audited.
    unsafe {
        ns_window.setCollectionBehavior(
            // Stay on this display whichever Space is active, and stay out
            // of Mission Control, window cycling and macOS fullscreen.
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenNone,
        );
    }
    // Cover the whole display (including the strip the menu bar uses), or
    // one edge of it. AppKit's origin is the bottom-left corner.
    let screen = ns_screen(monitor).context("the display is no longer connected")?;
    let mut frame = screen.frame();
    if let Some((edge, thickness, [left, top, width, height])) = strip {
        use crate::displays::ring::Edge;
        // Its part of the display first; AppKit counts up from the bottom.
        frame.origin.x += frame.size.width * left;
        frame.origin.y += frame.size.height * (1.0 - top - height);
        frame.size.width *= width;
        frame.size.height *= height;
        match edge {
            Edge::Top => {
                frame.origin.y += frame.size.height - thickness;
                frame.size.height = thickness;
            }
            Edge::Bottom => frame.size.height = thickness,
            Edge::Left => frame.size.width = thickness,
            Edge::Right => {
                frame.origin.x += frame.size.width - thickness;
                frame.size.width = thickness;
            }
        }
    }
    ns_window.setFrame_display(frame, true);
    Ok(())
}

/// A pop-out preview's window buttons in a row at the top of its own
/// picture, as in the operator's window, instead of over a title bar.
pub(crate) fn title_bar_in_window(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
}
