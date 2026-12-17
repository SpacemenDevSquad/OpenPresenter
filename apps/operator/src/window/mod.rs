//! The window itself, and what each system needs.

pub(crate) mod fonts;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "macos")]
pub(crate) mod title_bar;
