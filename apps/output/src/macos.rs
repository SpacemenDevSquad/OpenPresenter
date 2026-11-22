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
    let screen = monitor.ns_screen()?;
    // SAFETY: winit found this NSScreen in AppKit's own screen list, which
    // keeps it alive while the display is connected. Display changes are
    // processed on the main thread, where we are, so it can't be released
    // before we finish reading it on the next line.
    let screen: &NSScreen = unsafe { screen.cast::<NSScreen>().as_ref()? };
    // SAFETY: a plain getter, available since macOS 10.15 (we need 11). objc2
    // marks it `unsafe` only because the binding hasn't been audited.
    let name = unsafe { screen.localizedName() };
    Some(name.to_string())
}

/// Raises `window` above the menu bar and Dock, keeps it on its display
/// across Space switches, and sizes it to exactly cover the display it is on.
///
/// The window must be borderless and already placed on the target display.
/// Must be called on the main thread (winit creates windows there).
pub fn cover_display(window: &Window) -> anyhow::Result<()> {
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
    ns_window.setLevel(NSMainMenuWindowLevel + 1);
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
    // Cover the whole display, including the strip the menu bar uses.
    let screen = ns_window
        .screen()
        .context("the output window is not on any display")?;
    ns_window.setFrame_display(screen.frame(), true);
    Ok(())
}
