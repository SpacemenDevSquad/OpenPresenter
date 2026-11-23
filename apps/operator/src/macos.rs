//! macOS: making the menu bar's **Window** menu a real macOS Window menu
//! (ADR-0014).
//!
//! Slint builds the menu bar, but doesn't tell macOS which menu is the
//! Window menu. Once told, macOS fills it the way Finder's is: Fill,
//! Center, Move & Resize, Full Screen Tile, Move to (another display),
//! Bring All to Front and the list of windows. And AppKit's own "Enter
//! Full Screen" item, which it would otherwise add to the View menu, is
//! turned off; our Window menu has that item instead (the owner's
//! design).
//!
//! Everything here runs on the main thread, which the `MainThreadMarker`
//! checks.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSWindow};
use objc2_foundation::{MainThreadMarker, NSDictionary, NSNumber, NSString, NSUserDefaults};

/// The title of the menu that becomes the Window menu (as in `app.slint`).
const WINDOW_MENU_TITLE: &str = "Window";

/// Keeps AppKit's automatic items out of our menus. Call before the first
/// window is created:
/// - "Enter Full Screen" is not added to the View menu (our Window menu has
///   it). The setting is registered for this run only; nothing is written
///   to the user's preferences.
/// - Window tabbing is off, so "Show Tab Bar" and the tab items don't appear
///   (OpenPresenter has one window, not document tabs).
pub fn tidy_automatic_menu_items() {
    if let Some(main_thread) = MainThreadMarker::new() {
        NSWindow::setAllowsAutomaticWindowTabbing(false, main_thread);
    }
    let key = NSString::from_str("NSFullScreenMenuItemEverywhere");
    let no: Retained<AnyObject> = Retained::into_super(Retained::into_super(Retained::into_super(
        NSNumber::numberWithBool(false),
    )));
    let defaults = NSDictionary::from_id_slice(&[&*key], &[no]);
    // SAFETY: `standardUserDefaults` and `registerDefaults:` are safe to
    // call from any thread; the dictionary holds an NSString key and an
    // NSNumber value, which is what user defaults accept.
    unsafe {
        NSUserDefaults::standardUserDefaults().registerDefaults(&defaults);
    }
}

/// Tells macOS that the menu bar's "Window" menu is the app's Window menu,
/// so it adds its own window items to it. Returns false if the menu bar or
/// the menu isn't there (yet).
pub fn register_window_menu() -> bool {
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!("the Window menu can only be registered on the main thread");
        return false;
    };
    let app = NSApplication::sharedApplication(main_thread);
    // SAFETY: on the main thread (checked above), reading the main menu,
    // finding an item by title, reading its submenu and setting the
    // windows menu are plain AppKit property accesses. The menu objects are
    // retained for as long as they are used here.
    unsafe {
        let Some(main_menu) = app.mainMenu() else {
            return false;
        };
        let Some(item) = main_menu.itemWithTitle(&NSString::from_str(WINDOW_MENU_TITLE)) else {
            return false;
        };
        let Some(window_menu) = item.submenu() else {
            return false;
        };
        app.setWindowsMenu(Some(&window_menu));
    }
    tracing::debug!("registered the Window menu with macOS");
    true
}
