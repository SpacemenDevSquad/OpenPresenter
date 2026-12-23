//! Settings → Credits: the main libraries, components and fonts
//! OpenPresenter is built with, what each does, its license and a link
//! to its home page (ADR-0016).
//!
//! Only what OpenPresenter uses directly is listed. Licenses are as each
//! project states them (Cargo's metadata for Rust crates). Keep this list
//! up to date when a dependency is added or removed.

/// One project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Credit {
    pub name: &'static str,
    /// What OpenPresenter uses it for.
    pub what: &'static str,
    pub license: &'static str,
    /// Its home page.
    pub link: &'static str,
}

const fn credit(
    name: &'static str,
    what: &'static str,
    license: &'static str,
    link: &'static str,
) -> Credit {
    Credit {
        name,
        what,
        license,
        link,
    }
}

const MIT_APACHE: &str = "MIT or Apache-2.0";

const OFL: &str = "SIL Open Font License 1.1";

mod app;
mod fonts;
mod libraries;

/// Every credit, under its heading, in the order the page shows them.
pub const CREDITS: &[(&str, &[Credit])] = &[
    ("Foundations", libraries::FOUNDATIONS),
    ("Slides and pictures", libraries::SLIDES_AND_PICTURES),
    ("Files and imports", libraries::FILES_AND_IMPORTS),
    ("The app", app::THE_APP),
    ("Network", app::NETWORK),
    ("Fonts", fonts::FONTS),
];
