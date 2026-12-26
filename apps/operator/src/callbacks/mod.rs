//! Connects what is clicked and typed in the window to the controller: one
//! file per group of callbacks in `ui/`.

mod commands;
mod credits;
mod dialogs;
mod displays;
mod editor;
mod files;
mod library;
mod looks;
mod macros;
mod mirroring;
mod network;
mod overlays;
mod playlist;
mod settings;
mod show;
mod timers;
mod window;

use crate::ui::AppWindow;

/// Connects every callback of the window.
pub(crate) fn connect(ui: &AppWindow) {
    commands::connect(ui);
    credits::connect(ui);
    dialogs::connect(ui);
    displays::connect(ui);
    editor::connect(ui);
    files::connect(ui);
    library::connect(ui);
    looks::connect(ui);
    macros::connect(ui);
    mirroring::connect(ui);
    network::connect(ui);
    overlays::connect(ui);
    playlist::connect(ui);
    settings::connect(ui);
    show::connect(ui);
    timers::connect(ui);
    window::connect(ui);
}

/// A place in a list, from Slint's signed numbers.
fn place(value: i32) -> usize {
    usize::try_from(value).unwrap_or_default()
}
