//! Starts everything in order, shows the window until it closes, and ends.
//!
//! Only what the window needs to open happens here: checks and notices wait
//! until it is up.

use crate::controller::{self, Controller, with_controller};
use crate::ui::AppWindow;
use crate::{connection, hotkeys, previews};
use anyhow::Context;
use slint::ComponentHandle;
use std::path::PathBuf;

/// Opens the window, with the files to open, and returns once it closes.
pub(crate) fn run(debug: bool, files: Vec<PathBuf>) -> anyhow::Result<()> {
    // Before AppKit starts: "Enter Full Screen" lives in our Window menu,
    // not in View, and there are no window-tab items.
    #[cfg(target_os = "macos")]
    {
        crate::window::macos::tidy_automatic_menu_items();
        crate::window::menu_pictures::show_menu_pictures();
        crate::window::title_bar::prepare().context("could not start the window system")?;
    }
    let ui = AppWindow::new().context("could not create the window")?;
    #[cfg(target_os = "macos")]
    crate::window::title_bar::make_room(&ui);
    // Before anything is drawn (ADR-0002).
    crate::window::fonts::register_window_font();
    // Files opened from the system (ADR-0019): from Finder (macOS), from
    // later copies, and the ones this copy was started with. They wait
    // until the controller exists.
    #[cfg(target_os = "macos")]
    crate::window::macos::receive_opened_files();
    crate::opening::instance::listen();
    crate::opening::opened_files::arrived(files);

    let ui_handle = ui.as_weak();
    let previews = previews::Previews::start(move |drawn| {
        // Fails only once the UI has closed; the image no longer matters.
        let _ = ui_handle.upgrade_in_event_loop(move |_| with_controller(|c| c.drawn(drawn)));
    })?;

    let output_arguments = if debug {
        vec!["--debug".to_string()]
    } else {
        Vec::new()
    };
    let ui_handle = ui.as_weak();
    let link = connection::Link::start(output_arguments, move |event| {
        let _ = ui_handle.upgrade_in_event_loop(move |_| with_controller(|c| c.link_event(event)));
    })?;

    // Before the controller reads the macros and takes their hotkeys.
    hotkeys::start();
    controller::start(Controller::new(&ui, link, previews));
    crate::opening::opened_files::deliver();
    crate::callbacks::connect(&ui);
    with_controller(|c| c.start_library());
    crate::opening::drops::watch(&ui);
    ui.window().on_close_requested(|| {
        let mut quit = false;
        with_controller(|c| quit = c.quit());
        if quit {
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::HideWindow
        } else {
            slint::CloseRequestResponse::KeepWindowShown
        }
    });

    // Open on the main display (where the menu bar is), never on a display
    // the output may be covering: the output windows sit above everything
    // else there, so the operator window would be hidden. The main display
    // starts at (0, 0) in every OS's coordinates. (On Wayland, where apps
    // can't place windows, the compositor decides.)
    ui.window()
        .set_position(slint::LogicalPosition::new(60.0, 60.0));

    // The menu bar exists once the event loop runs: then make its Window
    // menu the macOS Window menu.
    #[cfg(target_os = "macos")]
    crate::window::menu::register_window_menu_soon(0);
    // Once the window is up: a notice if a program crashed (ADR-0016).
    slint::Timer::single_shot(std::time::Duration::from_millis(500), || {
        with_controller(|c| c.notice_crashes());
        // And if it was updated since it last ran (ADR-0018).
        with_controller(|c| c.notice_update_installed());
    });
    // Never at startup: a minute later, if the user turned checks on
    // (ADR-0018).
    slint::Timer::single_shot(controller::UPDATE_CHECK_DELAY, || {
        with_controller(|c| c.check_for_updates_if_due());
    });
    ui.run().context("the window closed unexpectedly")?;
    // A ready update is installed once OpenPresenter has ended (ADR-0018).
    with_controller(|c| c.install_waiting_update());
    controller::stop();
    Ok(())
}
