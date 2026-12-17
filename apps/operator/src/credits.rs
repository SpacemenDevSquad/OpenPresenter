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

/// Every credit, under its heading, in the order the page shows them.
pub const CREDITS: &[(&str, &[Credit])] = &[
    (
        "Foundations",
        &[
            credit(
                "Rust",
                "The language OpenPresenter is written in",
                MIT_APACHE,
                "https://www.rust-lang.org",
            ),
            credit(
                "Slint",
                "The operator window",
                "GPL-3.0",
                "https://slint.dev",
            ),
            credit(
                "winit",
                "The output windows",
                "Apache-2.0",
                "https://github.com/rust-windowing/winit",
            ),
            credit(
                "wgpu",
                "Drawing on the graphics card",
                MIT_APACHE,
                "https://wgpu.rs",
            ),
            credit(
                "GStreamer",
                "Video, sound, cameras and display capture",
                "LGPL-2.1",
                "https://gstreamer.freedesktop.org",
            ),
            credit(
                "gstreamer-rs",
                "GStreamer for Rust",
                MIT_APACHE,
                "https://gitlab.freedesktop.org/gstreamer/gstreamer-rs",
            ),
            credit(
                "SQLite",
                "The library database",
                "Public domain",
                "https://sqlite.org",
            ),
            credit(
                "rusqlite",
                "SQLite for Rust",
                "MIT",
                "https://github.com/rusqlite/rusqlite",
            ),
        ],
    ),
    (
        "Slides and pictures",
        &[
            credit(
                "cosmic-text",
                "Laying out text",
                MIT_APACHE,
                "https://github.com/pop-os/cosmic-text",
            ),
            credit(
                "tiny-skia",
                "Drawing slides",
                "BSD-3-Clause",
                "https://github.com/linebender/tiny-skia",
            ),
            credit(
                "resvg and usvg",
                "SVG drawings",
                MIT_APACHE,
                "https://github.com/linebender/resvg",
            ),
            credit(
                "image",
                "Reading pictures",
                MIT_APACHE,
                "https://github.com/image-rs/image",
            ),
            credit(
                "png",
                "PNG pictures",
                MIT_APACHE,
                "https://github.com/image-rs/image-png",
            ),
            credit(
                "gif",
                "Animated GIFs",
                MIT_APACHE,
                "https://github.com/image-rs/image-gif",
            ),
            credit(
                "webp",
                "WebP pictures",
                MIT_APACHE,
                "https://github.com/jaredforth/webp",
            ),
            credit(
                "hayro",
                "PowerPoint slides drawn as PDF",
                MIT_APACHE,
                "https://github.com/LaurenzV/hayro",
            ),
        ],
    ),
    (
        "Files and imports",
        &[
            credit(
                "serde",
                "Saving and reading data",
                MIT_APACHE,
                "https://serde.rs",
            ),
            credit(
                "serde_json",
                "JSON",
                MIT_APACHE,
                "https://github.com/serde-rs/json",
            ),
            credit(
                "postcard",
                "Presentation files",
                MIT_APACHE,
                "https://github.com/jamesmunns/postcard",
            ),
            credit(
                "brotli",
                "Compressing files",
                "BSD-3-Clause and MIT",
                "https://github.com/dropbox/rust-brotli",
            ),
            credit(
                "zip",
                "PowerPoint files",
                "MIT",
                "https://github.com/zip-rs/zip2",
            ),
            credit(
                "flate2",
                "Compressed data",
                MIT_APACHE,
                "https://github.com/rust-lang/flate2-rs",
            ),
            credit(
                "prost",
                "ProPresenter files",
                "Apache-2.0",
                "https://github.com/tokio-rs/prost",
            ),
            credit(
                "ProPresenter7-Proto",
                "ProPresenter 7's file format, by greyshirtguy",
                "MIT",
                "https://github.com/greyshirtguy/ProPresenter7-Proto",
            ),
        ],
    ),
    (
        "The app",
        &[
            credit(
                "interprocess",
                "The operator talking to the output engine",
                "0BSD or Apache-2.0",
                "https://github.com/kotauskas/interprocess",
            ),
            credit(
                "rfd",
                "Open and save dialogs",
                "MIT",
                "https://github.com/PolyMeilex/rfd",
            ),
            credit(
                "global-hotkey",
                "Hotkeys",
                MIT_APACHE,
                "https://github.com/tauri-apps/global-hotkey",
            ),
            credit(
                "ureq",
                "Checking for updates",
                MIT_APACHE,
                "https://github.com/algesten/ureq",
            ),
            credit(
                "rustls",
                "Secure connections for update checks",
                "Apache-2.0, ISC or MIT",
                "https://github.com/rustls/rustls",
            ),
            credit(
                "minisign-verify",
                "Checking that updates are genuine",
                "MIT",
                "https://github.com/jedisct1/rust-minisign-verify",
            ),
            credit(
                "chrono",
                "The time of day, for timers and log files",
                MIT_APACHE,
                "https://github.com/chronotope/chrono",
            ),
            credit(
                "keepawake",
                "Keeping the screen awake",
                "MIT",
                "https://github.com/segevfiner/keepawake-rs",
            ),
            credit(
                "pollster",
                "Starting the graphics card",
                MIT_APACHE,
                "https://github.com/zesterer/pollster",
            ),
            credit(
                "bytemuck",
                "Data for the graphics card",
                "Zlib, MIT or Apache-2.0",
                "https://github.com/Lokathor/bytemuck",
            ),
            credit(
                "objc2",
                "macOS windows and menus",
                "MIT",
                "https://github.com/madsmtm/objc2",
            ),
            credit(
                "windows-sys",
                "Windows windows",
                MIT_APACHE,
                "https://github.com/microsoft/windows-rs",
            ),
            credit(
                "thiserror and anyhow",
                "Errors",
                MIT_APACHE,
                "https://github.com/dtolnay/anyhow",
            ),
            credit(
                "tracing",
                "Logs",
                "MIT",
                "https://github.com/tokio-rs/tracing",
            ),
        ],
    ),
    (
        "Fonts",
        &[
            credit(
                "Noto Sans and Noto Serif",
                "Google",
                OFL,
                "https://notofonts.github.io",
            ),
            credit(
                "Montserrat",
                "Julieta Ulanovsky",
                OFL,
                "https://fonts.google.com/specimen/Montserrat",
            ),
            credit(
                "Oswald",
                "Vernon Adams",
                OFL,
                "https://fonts.google.com/specimen/Oswald",
            ),
            credit(
                "Open Sans",
                "Steve Matteson",
                OFL,
                "https://fonts.google.com/specimen/Open+Sans",
            ),
            credit(
                "Playfair Display",
                "Claus Eggers Sørensen",
                OFL,
                "https://fonts.google.com/specimen/Playfair+Display",
            ),
            credit(
                "Source Sans 3",
                "Paul D. Hunt",
                OFL,
                "https://fonts.google.com/specimen/Source+Sans+3",
            ),
            credit(
                "Inter",
                "Rasmus Andersson",
                OFL,
                "https://fonts.google.com/specimen/Inter",
            ),
            credit(
                "Bitter",
                "Huerta Tipográfica",
                OFL,
                "https://fonts.google.com/specimen/Bitter",
            ),
            credit(
                "Bebas Neue",
                "Dharma Type",
                OFL,
                "https://fonts.google.com/specimen/Bebas+Neue",
            ),
            credit(
                "Raleway",
                "Matt McInerney",
                OFL,
                "https://fonts.google.com/specimen/Raleway",
            ),
            credit(
                "Lora",
                "Cyreal",
                OFL,
                "https://fonts.google.com/specimen/Lora",
            ),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_credit_has_a_name_a_license_and_a_web_link() {
        for (heading, credits) in CREDITS {
            assert!(!heading.is_empty() && !credits.is_empty());
            for credit in *credits {
                assert!(
                    !credit.name.is_empty()
                        && !credit.what.is_empty()
                        && !credit.license.is_empty()
                );
                assert!(credit.link.starts_with("https://"), "{}", credit.name);
            }
        }
    }
}
