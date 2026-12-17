//! The window itself, and what each system needs.

#[cfg(target_os = "macos")]
mod bar_press;
pub(crate) mod fonts;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod menu;
#[cfg(target_os = "macos")]
pub(crate) mod menu_pictures;
#[cfg(target_os = "macos")]
pub(crate) mod title_bar;
#[cfg(target_os = "macos")]
mod title_bar_watcher;
