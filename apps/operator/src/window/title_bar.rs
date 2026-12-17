//! macOS: the top bar is the window's title bar too (ADR-0020). The system's
//! title bar is see-through and lies over ours, so only its three buttons
//! show, moved to the middle of our bar.
//!
//! macOS puts the buttons back whenever it lays its title bar out again (a
//! new size or title, leaving full screen), so they are checked on those
//! window events, before every drawing and when `title_bar_watcher` hears
//! that they moved. Dragging an empty part of the bar moves the window, and
//! a double-click does what the user chose in System Settings.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use super::bar_press::BarPress;
use crate::ui;
use objc2_app_kit::{NSApplication, NSView, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::{MainThreadMarker, NSPoint, NSString, NSUserDefaults, ns_string};
use slint::ComponentHandle;
use slint::winit_030::winit::event::{ElementState, MouseButton, WindowEvent};
use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
use slint::winit_030::winit::window::Window;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// The height whose middle is the top bar's in `app.slint`: the bar (44)
/// and the gap (8) above and below it.
const BAR_HEIGHT: f64 = 60.0;
/// The first button's left edge, and from one button to the next.
const FIRST_BUTTON: f64 = 22.0;
const BUTTON_STEP: f64 = 20.0;
/// Where the bar's own buttons start, from its left edge.
const BUTTONS_WIDTH: f32 = 80.0;

thread_local! {
    /// The mouse button over the empty parts of the bar.
    static PRESS: RefCell<BarPress> = RefCell::default();
    /// The operator window.
    static UI: RefCell<Option<slint::Weak<ui::AppWindow>>> = const { RefCell::new(None) };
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
    UI.with(|stored| *stored.borrow_mut() = Some(ui.as_weak()));
    ui.set_window_buttons_width(BUTTONS_WIDTH);
}

/// A window event of the operator window, before Slint gets it.
pub fn window_event(
    ui: &crate::ui::AppWindow,
    window: &slint::Window,
    event: &WindowEvent,
) -> EventResult {
    match event {
        WindowEvent::Resized(_) | WindowEvent::Focused(_) | WindowEvent::RedrawRequested => {
            place_buttons();
        }
        WindowEvent::CursorMoved { position, .. } => {
            let position = position.to_logical::<f64>(f64::from(window.scale_factor()));
            if PRESS.with_borrow_mut(|press| press.pointer_moved(position.x, position.y)) {
                let moved = window.with_winit_window(Window::drag_window);
                if let Some(Err(error)) = moved {
                    tracing::debug!(%error, "couldn't move the window");
                }
            }
        }
        // Slint sees neither the press nor the release: when the window
        // moves, the system keeps the release to itself.
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } if ui.get_over_empty_bar() => {
            if PRESS.with_borrow_mut(|press| press.pressed(Instant::now())) {
                double_clicked(window);
            }
            return EventResult::PreventDefault;
        }
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } if PRESS.with_borrow_mut(BarPress::released) => {
            return EventResult::PreventDefault;
        }
        _ => {}
    }
    EventResult::Propagate
}

/// Full screen has begun or ended, also by the green button, which our
/// menu doesn't know of. Slint would go on believing the old state,
/// as the last resize comes before winit has the new one.
pub(super) fn full_screen_changed() {
    let Some(ui) = UI.with_borrow(|ui| ui.as_ref().and_then(slint::Weak::upgrade)) else {
        return;
    };
    let window = ui.window();
    let full_screen = window.with_winit_window(|window| window.fullscreen().is_some());
    let Some(full_screen) = full_screen else {
        return;
    };
    if window.is_fullscreen() != full_screen {
        window.set_fullscreen(full_screen);
    }
    show_full_screen(&ui, full_screen);
    place_buttons();
}

/// Full screen is about to end: the top bar makes room before the window's
/// buttons are back.
pub(super) fn full_screen_ending() {
    if let Some(ui) = UI.with_borrow(|ui| ui.as_ref().and_then(slint::Weak::upgrade)) {
        show_full_screen(&ui, false);
    }
}

/// The top bar and the Window menu follow full screen.
fn show_full_screen(ui: &ui::AppWindow, full_screen: bool) {
    let app_actions = ui.global::<ui::AppActions>();
    if app_actions.get_window_full_screen() != full_screen {
        app_actions.set_window_full_screen(full_screen);
        super::menu::register_window_menu_soon(0);
    }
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
pub(super) fn place_buttons() {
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
    let [Some(close), Some(miniaturize), Some(zoom)] = &buttons else {
        return;
    };
    // The buttons are in the title bar's view, which fills a container.
    // SAFETY: reading a view's superview on the main thread (the caller
    // holds its marker); the views are retained while used here.
    let container = unsafe { close.superview().and_then(|bar| bar.superview()) };
    let Some(container) = container else {
        return;
    };
    let views: [&NSView; 4] = [&container, close, miniaturize, zoom];
    super::title_bar_watcher::watch(window, &views);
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
