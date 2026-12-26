//! macOS: making the menu bar's **Window** menu a real macOS Window menu
//! (ADR-0015), and receiving files opened from Finder (ADR-0019).
//!
//! Slint builds the menu bar, but doesn't tell macOS which menu is the
//! Window menu. Once told, macOS fills it the way Finder's is: Fill,
//! Center, Move & Resize, Full Screen Tile, Move to (another display),
//! Bring All to Front and the list of windows. And AppKit's own "Enter
//! Full Screen" item, which it would otherwise add to the View menu, is
//! turned off; our Window menu has that item instead (the owner's
//! design). On Catalina, the menu bar is also set again once it is
//! ready, or a second app menu shows until the app is switched away from.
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
    // finding an item by title, reading its submenu, and setting the
    // windows menu and the main menu are plain AppKit property accesses.
    // The menu objects are retained for as long as they are used here.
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
        // Catalina draws an app menu of its own while the app opens, before
        // Slint sets ours, and keeps it beside ours (as a second Apple logo)
        // until the app is switched away from. Setting the menu bar again
        // makes it draw only ours. Once is enough.
        if !MENU_BAR_REDRAWN.replace(true) {
            app.setMainMenu(None);
            app.setMainMenu(Some(&main_menu));
        }
    }
    tracing::debug!("registered the Window menu with macOS");
    true
}

thread_local! {
    /// Whether the menu bar has been set again after launch.
    static MENU_BAR_REDRAWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// ---------------------------------------------------------------------------
// Files opened from Finder (ADR-0019)
// ---------------------------------------------------------------------------

use objc2::runtime::{AnyClass, Sel};
use objc2::sel;
use objc2_foundation::{NSArray, NSURL};

/// `application:openURLs:`, added to winit's own application delegate:
/// macOS calls it with files double-clicked in Finder or dropped on the
/// Dock icon, at launch or while running. (winit installs a delegate and
/// panics if it is replaced, so it is taught this one method instead.)
///
/// Called by the Objective-C runtime, so it must never unwind: nothing in it
/// panics, and a panic would abort.
unsafe extern "C" fn open_urls(
    _delegate: *mut AnyObject,
    _command: Sel,
    _application: *mut AnyObject,
    urls: *mut NSArray<NSURL>,
) {
    // SAFETY: macOS passes the array of URLs, alive for this call.
    let Some(urls) = (unsafe { urls.as_ref() }) else {
        return;
    };
    let paths = urls
        .iter()
        // SAFETY: a plain getter on a URL macOS handed us.
        .filter(|url| unsafe { url.isFileURL() })
        // SAFETY: as above.
        .filter_map(|url| unsafe { url.path() })
        .map(|path| std::path::PathBuf::from(path.to_string()))
        .collect();
    crate::opening::opened_files::arrived(paths);
}

/// Listens for files opened from Finder. Call once the event loop exists
/// (after the first window is made, when winit has set its delegate) and
/// before it runs, so a file that launched OpenPresenter arrives too.
pub fn receive_opened_files() {
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!("files opened from Finder can only be received on the main thread");
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    // SAFETY: reading the delegate property on the main thread.
    let Some(delegate) = (unsafe { app.delegate() }) else {
        tracing::warn!("there's no application delegate to receive opened files");
        return;
    };
    // SAFETY: a protocol object is the object itself, seen through one of
    // its protocols; here it is seen as a plain object, to find its class.
    let object: &AnyObject = unsafe { &*std::ptr::from_ref(&*delegate).cast::<AnyObject>() };
    let class: &AnyClass = object.class();
    let added = {
        // The method's types: returns void; takes self, the selector, the
        // application and the array of URLs ("v@:@@").
        let types = c"v@:@@";
        let implementation: unsafe extern "C" fn(
            *mut AnyObject,
            Sel,
            *mut AnyObject,
            *mut NSArray<NSURL>,
        ) = open_urls;
        // SAFETY: `open_urls` has exactly the signature the types describe,
        // which is `application:openURLs:`'s. Adding a method to the
        // delegate's class changes nothing else, and fails (false) if the
        // class already has one.
        unsafe {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(class).cast_mut().cast(),
                sel!(application:openURLs:).as_ptr(),
                Some(std::mem::transmute::<
                    unsafe extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, *mut NSArray<NSURL>),
                    unsafe extern "C" fn(),
                >(implementation)),
                types.as_ptr(),
            )
        }
    };
    if objc2::runtime::Bool::from_raw(added).as_bool() {
        tracing::debug!("listening for files opened from Finder");
    } else {
        tracing::warn!("the application delegate already handles opened files");
    }
}
