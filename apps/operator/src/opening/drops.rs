//! Files dragged onto the window from Finder, Explorer or a file manager
//! (ADR-0006). The same winit hook passes key events to
//! [`crate::hotkeys`] (ADR-0015), and on macOS the top bar's to
//! `title_bar` (ADR-0020).
//!
//! Slint has no event for files dropped from outside the app, so this reads
//! winit's `DroppedFile` through Slint's winit hook (its `unstable-winit-030`
//! feature; the operator doesn't depend on winit itself). Where the window
//! isn't a winit window, or winit doesn't report drops (Wayland), nothing
//! happens and the File menu still imports.
//!
//! winit reports each file of a drop separately, so they are collected for
//! a moment and handled together: dropping twenty songs asks for a category
//! once. A drop that arrives while a dialog is open waits until it closes.
//!
//! winit doesn't say *where* a file was dropped. To drop pictures, videos
//! and sounds into a slide of the Show grid (ADR-0006), the mouse position
//! is read from the system when the first file of a drop arrives: AppKit
//! on macOS, `GetCursorPos` on Windows. Elsewhere it is unknown (Wayland
//! doesn't tell apps), and the selected slide is used instead.
//!
//! While files hover over the window, the same position is read every
//! [`HOVER_POLL`] and handed to Slint as a pointer move, so the slide under
//! the mouse is highlighted (only when it moves; it stops on drop or when
//! the drag leaves).

use crate::ui;
use slint::ComponentHandle;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

/// How long to wait for more files of the same drop.
const COLLECT_FOR: Duration = Duration::from_millis(150);

/// How often the mouse is read while files hover over the window.
const HOVER_POLL: Duration = Duration::from_millis(50);

thread_local! {
    static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// Where the mouse was in the window when the drop started, in logical
    /// pixels.
    static POSITION: RefCell<Option<slint::LogicalPosition>> = const { RefCell::new(None) };
    static TIMER: slint::Timer = slint::Timer::default();
    /// Reads the mouse while files hover over the window.
    static HOVER_TIMER: slint::Timer = slint::Timer::default();
    /// Where the mouse was last time (only a move is passed on).
    static LAST_HOVER: RefCell<Option<slint::LogicalPosition>> = const { RefCell::new(None) };
    /// The operator window, for the hover highlight.
    static UI: RefCell<Option<slint::Weak<crate::ui::AppWindow>>> = const { RefCell::new(None) };
}

/// Starts watching `window` for dropped files.
pub fn watch(ui: &crate::ui::AppWindow) {
    use slint::ComponentHandle;
    UI.with(|stored| *stored.borrow_mut() = Some(ui.as_weak()));
    // Slint keeps one winit hook per window: key events go to the
    // hotkeys first (ADR-0015).
    ui.window().on_winit_window_event(|window, event| {
        if let EventResult::PreventDefault = crate::hotkeys::window_event(event) {
            return EventResult::PreventDefault;
        }
        #[cfg(target_os = "macos")]
        if let Some(ui) = UI.with(|ui| ui.borrow().as_ref().and_then(slint::Weak::upgrade))
            && let EventResult::PreventDefault =
                crate::window::title_bar::window_event(&ui, window, event)
        {
            return EventResult::PreventDefault;
        }
        match event {
            WindowEvent::HoveredFile(_) => start_hover(),
            WindowEvent::HoveredFileCancelled => stop_hover(),
            _ => {}
        }
        if let WindowEvent::DroppedFile(path) = event {
            stop_hover();
            tracing::debug!(file = %path.display(), "file dropped on the window");
            let first = DROPPED.with(|dropped| {
                let mut dropped = dropped.borrow_mut();
                dropped.push(path.clone());
                dropped.len() == 1
            });
            if first {
                let position = window.with_winit_window(pointer::in_window).flatten();
                POSITION.with(|stored| *stored.borrow_mut() = position);
            }
            deliver_soon();
        }
        EventResult::Propagate
    });
}

/// Files started hovering over the window: highlight the slide under the
/// mouse as it moves (ADR-0006).
fn start_hover() {
    LAST_HOVER.with(|last| *last.borrow_mut() = None);
    HOVER_TIMER.with(|timer| {
        if !timer.running() {
            timer.start(slint::TimerMode::Repeated, HOVER_POLL, follow_hover);
        }
    });
}

/// Dropped or gone: no highlight.
fn stop_hover() {
    HOVER_TIMER.with(slint::Timer::stop);
    if let Some(ui) = UI.with(|stored| stored.borrow().as_ref().and_then(slint::Weak::upgrade)) {
        ui.global::<ui::Show>().set_files_hovering(false);
    }
}

/// Passes a mouse move to Slint, so the slide card under it reports itself
/// (`pointed-slide`) and shows as the drop target.
fn follow_hover() {
    use slint::ComponentHandle;
    let Some(ui) = UI.with(|stored| stored.borrow().as_ref().and_then(slint::Weak::upgrade)) else {
        return;
    };
    let Some(position) = ui.window().with_winit_window(pointer::in_window).flatten() else {
        return;
    };
    // Outside the window: the drag left (in case the system didn't say).
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    if position.x < 0.0 || position.y < 0.0 || position.x > size.width || position.y > size.height {
        stop_hover();
        return;
    }
    let moved = LAST_HOVER.with(|last| last.borrow_mut().replace(position) != Some(position));
    if !moved {
        return;
    }
    let show = ui.global::<ui::Show>();
    show.set_files_hovering(true);
    show.set_pointed_slide(-1);
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
}

fn deliver_soon() {
    TIMER.with(|timer| timer.start(slint::TimerMode::SingleShot, COLLECT_FOR, deliver));
}

fn deliver() {
    let paths = DROPPED.with(|dropped| std::mem::take(&mut *dropped.borrow_mut()));
    if paths.is_empty() {
        return;
    }
    let position = POSITION.with(|stored| *stored.borrow());
    let delivered = crate::controller::try_with_controller(|controller| {
        controller.files_dropped(paths.clone(), position);
    });
    if !delivered {
        // The controller is busy (a dialog is open): try again later,
        // keeping the order the files arrived in.
        DROPPED.with(|dropped| {
            let mut dropped = dropped.borrow_mut();
            let newer = std::mem::replace(&mut *dropped, paths);
            dropped.extend(newer);
        });
        deliver_soon();
    }
}

/// Where the mouse is (ADR-0006), read from the system: winit doesn't say
/// where files are dropped.
mod pointer {
    use slint::LogicalPosition;
    use slint::winit_030::winit::window::Window;

    /// The mouse position in `window`'s content, in logical pixels, if the
    /// system tells.
    pub fn in_window(window: &Window) -> Option<LogicalPosition> {
        let scale = window.scale_factor();
        let content = window.inner_position().ok()?;
        let (x, y) = on_screen(scale)?;
        Some(LogicalPosition::new(
            (x - f64::from(content.x)) as f32 / scale as f32,
            (y - f64::from(content.y)) as f32 / scale as f32,
        ))
    }

    /// The mouse position on the screen, in physical pixels from the top
    /// left of the main display (as winit's window positions are).
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)]
    fn on_screen(scale: f64) -> Option<(f64, f64)> {
        use objc2_app_kit::{NSEvent, NSScreen};
        use objc2_foundation::MainThreadMarker;
        // Drops are delivered on the main thread.
        let main_thread = MainThreadMarker::new()?;
        // SAFETY: `mouseLocation` is a class method with no arguments that
        // only reads the current mouse position; called on the main
        // thread (checked above).
        let location = unsafe { NSEvent::mouseLocation() };
        // AppKit counts points up from the bottom of the main display (the
        // first screen).
        let main_height = NSScreen::screens(main_thread)
            .iter()
            .next()?
            .frame()
            .size
            .height;
        Some((location.x * scale, (main_height - location.y) * scale))
    }

    #[cfg(target_os = "windows")]
    #[allow(unsafe_code)]
    fn on_screen(_scale: f64) -> Option<(f64, f64)> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: `GetCursorPos` writes the cursor's screen position (in
        // physical pixels) into the `POINT` it is given, which lives for
        // the whole call.
        let found = unsafe { GetCursorPos(&mut point) };
        (found != 0).then(|| (f64::from(point.x), f64::from(point.y)))
    }

    /// Unknown elsewhere (Wayland doesn't tell apps where the mouse is).
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn on_screen(_scale: f64) -> Option<(f64, f64)> {
        None
    }
}
