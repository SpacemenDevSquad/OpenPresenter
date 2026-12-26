//! Starts everything in order, shows the window until it closes, and ends.
//!
//! Only what the window needs to open happens here: checks and notices wait
//! until it is up.

use crate::controller::window::show_error;
use crate::controller::{self, Controller, with_controller};
use crate::ui::AppWindow;
use crate::{connection, hotkeys, previews};
use anyhow::Context;
use slint::ComponentHandle;
use std::path::PathBuf;

/// Sets up the window system, before any dialog or window opens.
pub(crate) fn prepare() -> anyhow::Result<()> {
    // Before AppKit starts: "Enter Full Screen" lives in our Window menu,
    // not in View, and there are no window-tab items.
    #[cfg(target_os = "macos")]
    {
        crate::window::macos::tidy_automatic_menu_items();
        crate::window::menu_pictures::show_menu_pictures();
        crate::window::title_bar::prepare().context("could not start the window system")?;
    }
    Ok(())
}

/// Opens the window, with the files to open, and returns once it closes:
/// whether OpenPresenter should then start again. `library_problem` is
/// shown once the window is up.
pub(crate) fn run(
    debug: bool,
    files: Vec<PathBuf>,
    library_problem: Option<String>,
) -> anyhow::Result<bool> {
    let ui = AppWindow::new().context("could not create the window")?;
    #[cfg(target_os = "macos")]
    crate::window::title_bar::make_room(&ui);
    crate::window::fonts::register_window_font();
    // Read only when a slide needs a font that isn't bundled (ADR-0002).
    if let Ok(folder) = database::fonts_folder() {
        slide_render::set_added_fonts_folder(folder);
    }
    // Files opened from Finder, later copies or the command line wait until
    // the controller exists (ADR-0019).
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
    #[cfg(target_os = "linux")]
    crate::messages::linux::watch(&ui);
    #[cfg(target_os = "windows")]
    crate::messages::look::follow_theme(&ui);
    with_controller(|c| c.start_library());
    // Networking left on listens again, on a thread of its own (ADR-0023).
    with_controller(|c| c.start_network_if_on());
    crate::opening::drops::watch(&ui);
    // Quitting ends the event loop itself, once any question is answered.
    ui.window().on_close_requested(|| {
        with_controller(|c| c.quit());
        slint::CloseRequestResponse::KeepWindowShown
    });

    // On the main display, which starts at (0, 0) everywhere: output windows
    // sit above everything on theirs and would hide this one.
    ui.window()
        .set_position(slint::LogicalPosition::new(60.0, 60.0));

    // The menu bar exists once the event loop runs: then make its Window
    // menu the macOS Window menu.
    #[cfg(target_os = "macos")]
    crate::window::menu::register_window_menu_soon(0);
    // Once the window is up: a notice if a program crashed (ADR-0016).
    slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
        if let Some(problem) = &library_problem {
            show_error("Couldn't change the library", problem);
        }
        with_controller(|c| c.notice_crashes());
        with_controller(|c| c.notice_update_installed());
    });
    // Not while the window and the output are still starting (ADR-0004).
    slint::Timer::single_shot(controller::FIRST_BACKUP_DELAY, || {
        with_controller(|c| c.start_backups());
    });
    // Never at startup: a minute later, if the user turned checks on
    // (ADR-0018).
    slint::Timer::single_shot(controller::UPDATE_CHECK_DELAY, || {
        with_controller(|c| c.check_for_updates_if_due());
        with_controller(|c| c.check_web_remote_if_asked());
    });
    ui.run().context("the window closed unexpectedly")?;
    // A ready update is installed once OpenPresenter has ended (ADR-0018).
    let mut restart = false;
    with_controller(|c| restart = c.end());
    controller::stop();
    Ok(restart)
}
