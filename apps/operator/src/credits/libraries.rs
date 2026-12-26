//! The libraries that draw, read and save.

use super::{Credit, MIT_APACHE, credit};

/// The language and the libraries the two programs are built on.
pub const FOUNDATIONS: &[Credit] = &[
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
];

/// Drawing slides, and reading pictures and video.
pub const SLIDES_AND_PICTURES: &[Credit] = &[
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
];

/// Saving files, and reading other programs' files.
pub const FILES_AND_IMPORTS: &[Credit] = &[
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
];
