//! macOS: the top bar is the window's title bar too (ADR-0020). The system's
//! title bar is see-through and lies over ours, so only its three buttons
//! show, moved to the middle of our bar.
//!
//! macOS puts the buttons back whenever it lays its title bar out again (a
//! new size or title, leaving full screen), so they are checked on those
//! window events and before every drawing. Pressing an empty part of the bar
//! moves the window, and a double-click does what the user chose in System
//! Settings.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use crate::ui;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::{MainThreadMarker, NSPoint, NSString, NSUserDefaults, ns_string};
use slint::ComponentHandle;
use slint::winit_030::winit::event::{ElementState, MouseButton, WindowEvent};
use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
use slint::winit_030::winit::window::Window;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// The height whose middle is the top bar's in `app.slint`: the bar (44)
/// and the gap (8) above and below it.
const BAR_HEIGHT: f64 = 60.0;
/// The first button's left edge, and from one button to the next.
const FIRST_BUTTON: f64 = 22.0;
const BUTTON_STEP: f64 = 20.0;
/// Where the bar's own buttons start, from its left edge.
const BUTTONS_WIDTH: f32 = 80.0;
/// Two presses this close together are a double-click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

thread_local! {
    /// When an empty part of the bar was last pressed.
    static LAST_PRESS: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Makes the first window (the operator window) one with a see-through
/// title bar over its content. Call before any window is created; other
/// windows keep the usual title bar.
pub fn prepare() -> Result<(), slint::PlatformError> {
    let first = Cell::new(true);
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(move |attributes| {
            if first.replace(false) {
                attributes
                    .with_titlebar_transparent(true)
                    .with_title_hidden(true)
                    .with_fullsize_content_view(true)
            } else {
                attributes
            }
        })
        .select()
}

/// Leaves room for the buttons in the top bar.
pub fn make_room(ui: &crate::ui::AppWindow) {
    ui.set_window_buttons_width(BUTTONS_WIDTH);
}

/// A window event of the operator window, before Slint gets it.
pub fn window_event(
    ui: &crate::ui::AppWindow,
    window: &slint::Window,
    event: &WindowEvent,
) -> EventResult {
    match event {
        WindowEvent::Resized(_) => {
            place_buttons();
            // The green button and Esc change this without our menu.
            let full_screen = window.is_fullscreen();
            let app_actions = ui.global::<ui::AppActions>();
            if app_actions.get_window_full_screen() != full_screen {
                app_actions.set_window_full_screen(full_screen);
                super::menu::register_window_menu_soon(0);
            }
        }
        WindowEvent::Focused(_) | WindowEvent::RedrawRequested => place_buttons(),
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } if ui.get_over_empty_bar() => {
            let now = Instant::now();
            let last = LAST_PRESS.replace(Some(now));
            if last.is_some_and(|last| now.duration_since(last) < DOUBLE_CLICK) {
                LAST_PRESS.set(None);
                double_clicked(window);
            } else {
                // The system moves the window from here on, and keeps the
                // release to itself: Slint must not see the press either.
                let moved = window.with_winit_window(Window::drag_window);
                if let Some(Err(error)) = moved {
                    tracing::debug!(%error, "couldn't move the window");
                }
            }
            return EventResult::PreventDefault;
        }
        _ => {}
    }
    EventResult::Propagate
}

/// System Settings → Desktop & Dock → "Double-click a window's title bar to".
fn double_clicked(window: &slint::Window) {
    // SAFETY: reading the user's defaults is allowed from any thread.
    let choice: Option<objc2::rc::Retained<NSString>> = unsafe {
        NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleActionOnDoubleClick"))
    };
    match choice.map(|choice| choice.to_string()).as_deref() {
        Some("None") => {}
        Some("Minimize") => window.set_minimized(true),
        _ => window.set_maximized(!window.is_maximized()),
    }
}

/// Puts the three buttons in the middle of the top bar's height, if they
/// aren't there.
fn place_buttons() {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    for window in &NSApplication::sharedApplication(main_thread).windows() {
        let mask = window.styleMask();
        // Only our window has its content under the title bar. In full
        // screen the system shows the buttons in a bar of its own.
        if mask.contains(NSWindowStyleMask::FullSizeContentView)
            && !mask.contains(NSWindowStyleMask::FullScreen)
        {
            place_buttons_of(window);
        }
    }
}

fn place_buttons_of(window: &NSWindow) {
    let buttons = [
        NSWindowButton::NSWindowCloseButton,
        NSWindowButton::NSWindowMiniaturizeButton,
        NSWindowButton::NSWindowZoomButton,
    ]
    .map(|kind| window.standardWindowButton(kind));
    let [Some(close), Some(_), Some(_)] = &buttons else {
        return;
    };
    // The buttons are in the title bar's view, which fills a container.
    // SAFETY: reading a view's superview on the main thread (the caller
    // holds its marker); the views are retained while used here.
    let container = unsafe { close.superview().and_then(|bar| bar.superview()) };
    let Some(container) = container else {
        return;
    };
    let mut frame = container.frame();
    if frame.size.height != BAR_HEIGHT {
        frame.size.height = BAR_HEIGHT;
        // AppKit counts up from the bottom.
        frame.origin.y = window.frame().size.height - BAR_HEIGHT;
        // SAFETY: setting a view's frame on the main thread.
        unsafe { container.setFrame(frame) };
    }
    for (index, button) in buttons.iter().flatten().enumerate() {
        let place = NSPoint::new(
            FIRST_BUTTON + BUTTON_STEP * index as f64,
            (BAR_HEIGHT - button.frame().size.height) / 2.0,
        );
        if button.frame().origin != place {
            // SAFETY: as above.
            unsafe { button.setFrameOrigin(place) };
        }
    }
}
