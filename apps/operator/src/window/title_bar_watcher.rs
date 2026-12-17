//! Hears from macOS when it has moved the window's three buttons, and when
//! full screen has begun or ended (ADR-0020).
//!
//! macOS puts the buttons back whenever it lays its title bar out: for a
//! new title, size or "unsaved changes" dot, some time after the change
//! itself. winit reports none of that, and its last resize on leaving full
//! screen comes before it knows that full screen is over.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, sel};
use objc2_app_kit::{
    NSView, NSViewFrameDidChangeNotification, NSWindow, NSWindowDidEnterFullScreenNotification,
    NSWindowDidExitFullScreenNotification, NSWindowWillExitFullScreenNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};
use std::cell::{Cell, OnceCell};

thread_local! {
    /// Kept for as long as the app runs: macOS doesn't keep it.
    static WATCHER: OnceCell<Retained<Watcher>> = const { OnceCell::new() };
    /// The buttons will be put in place in a moment.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

declare_class!(
    struct Watcher;

    // SAFETY: NSObject has no rules for its subclasses, the class has no
    // state, and it doesn't implement `Drop`.
    unsafe impl ClassType for Watcher {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "OpenPresenterTitleBarWatcher";
    }

    impl DeclaredClass for Watcher {}

    // SAFETY: the methods have the signature of a notification's: they
    // take the notification and return nothing.
    unsafe impl Watcher {
        #[method(buttonsMoved:)]
        fn buttons_moved(&self, _notification: &NSNotification) {
            // Not now: macOS is in the middle of its layout, and would
            // only lay the bar out again.
            if !WAITING.replace(true) {
                soon(|| {
                    WAITING.set(false);
                    super::title_bar::place_buttons();
                });
            }
        }

        #[method(fullScreenChanged:)]
        fn full_screen_changed(&self, _notification: &NSNotification) {
            // winit hears of it at the same time, maybe after us.
            soon(super::title_bar::full_screen_changed);
        }

        #[method(fullScreenEnding:)]
        fn full_screen_ending(&self, _notification: &NSNotification) {
            soon(super::title_bar::full_screen_ending);
        }
    }
);

/// Runs `work` on the window thread, after what it is doing now.
fn soon(work: fn()) {
    if let Err(error) = slint::invoke_from_event_loop(work) {
        tracing::debug!(%error, "the window is closing");
    }
}

/// Starts watching the window, its buttons and the view that holds them.
/// Only the first call does anything.
pub(super) fn watch(window: &NSWindow, views: &[&NSView]) {
    WATCHER.with(|stored| {
        stored.get_or_init(|| {
            let main_thread = objc2_foundation::MainThreadMarker::from(window);
            // SAFETY: a plain `init` of a class without state.
            let watcher: Retained<Watcher> =
                unsafe { msg_send_id![main_thread.alloc::<Watcher>(), init] };
            // SAFETY: the names are constants of AppKit.
            let (moved, entered, leaving, left) = unsafe {
                (
                    NSViewFrameDidChangeNotification,
                    NSWindowDidEnterFullScreenNotification,
                    NSWindowWillExitFullScreenNotification,
                    NSWindowDidExitFullScreenNotification,
                )
            };
            for view in views {
                observe(&watcher, sel!(buttonsMoved:), moved, view);
            }
            for name in [entered, left] {
                observe(&watcher, sel!(fullScreenChanged:), name, window);
            }
            observe(&watcher, sel!(fullScreenEnding:), leaving, window);
            watcher
        });
    });
}

fn observe(
    watcher: &Watcher,
    method: objc2::runtime::Sel,
    name: &NSNotificationName,
    object: &AnyObject,
) {
    // SAFETY: the watcher has the method, which takes a notification, and
    // it is never freed, so the center never calls one that is gone.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            watcher,
            method,
            Some(name),
            Some(object),
        );
    }
}
