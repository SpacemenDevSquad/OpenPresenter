//! Shows the pictures in menus on macOS 27 and later, such as the color
//! beside each label in Set Label (ADR-0005).
//!
//! From macOS 27 on, AppKit hides the pictures of menu items unless each
//! item asks for its own to be seen. Slint doesn't, so this asks for it,
//! whenever a menu is about to open.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send, msg_send_id, mutability, sel};
use objc2_app_kit::{NSMenu, NSMenuDidBeginTrackingNotification};
use objc2_foundation::{MainThreadMarker, NSInteger, NSNotification, NSNotificationCenter};
use std::cell::OnceCell;

/// `NSMenuItemImageVisibilityVisible`.
const VISIBLE: NSInteger = 1;

thread_local! {
    /// Kept for as long as the app runs: macOS doesn't keep it.
    static WATCHER: OnceCell<Retained<MenuWatcher>> = const { OnceCell::new() };
}

declare_class!(
    struct MenuWatcher;

    // SAFETY: NSObject has no rules for its subclasses, the class has no
    // state, and it doesn't implement `Drop`.
    unsafe impl ClassType for MenuWatcher {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "OpenPresenterMenuWatcher";
    }

    impl DeclaredClass for MenuWatcher {}

    // SAFETY: the method has the signature of a notification's: it takes
    // the notification and returns nothing.
    unsafe impl MenuWatcher {
        #[method(menuOpening:)]
        fn menu_opening(&self, notification: &NSNotification) {
            // SAFETY: this notification's object is the menu, by AppKit's
            // documentation; `isKindOfClass:` checks it all the same.
            let menu: Option<Retained<NSMenu>> = unsafe {
                notification
                    .object()
                    .filter(|object| {
                        let is_menu: bool = msg_send![object, isKindOfClass: NSMenu::class()];
                        is_menu
                    })
                    .map(|object| Retained::cast(object))
            };
            if let Some(menu) = menu {
                show_pictures(&menu);
            }
        }
    }
);

/// Starts watching for menus. Only the first call does anything.
pub fn show_menu_pictures() {
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!("menus can only be watched on the main thread");
        return;
    };
    WATCHER.with(|stored| {
        stored.get_or_init(|| {
            // SAFETY: a plain `init` of a class without state. The watcher
            // has the method, which takes a notification, and it is never
            // freed, so the center never calls one that is gone. The name
            // is a constant of AppKit.
            unsafe {
                let watcher: Retained<MenuWatcher> =
                    msg_send_id![main_thread.alloc::<MenuWatcher>(), init];
                NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                    &watcher,
                    sel!(menuOpening:),
                    Some(NSMenuDidBeginTrackingNotification),
                    None,
                );
                watcher
            }
        });
    });
}

/// Asks for every picture in `menu`, and in the menus inside it, to be seen.
fn show_pictures(menu: &NSMenu) {
    // SAFETY: on the main thread, where AppKit sends its notifications and
    // where menus are used. The property is set only on systems that have
    // it, and takes an NSInteger.
    unsafe {
        for item in &menu.itemArray() {
            if item.image().is_some() && item.respondsToSelector(sel!(setPreferredImageVisibility:))
            {
                let _: () = msg_send![item, setPreferredImageVisibility: VISIBLE];
            }
            if let Some(submenu) = item.submenu() {
                show_pictures(&submenu);
            }
        }
    }
}
