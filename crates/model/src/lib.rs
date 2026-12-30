//! # OpenPresenter model
//!
//! The plain data types everything else is built on: decks, slides,
//! sections, arrangements and (later) themes.
//!
//! ## Boundaries
//!
//! - **Pure data.** No file I/O, no rendering, no UI, no networking.
//! - Depends on no other OpenPresenter crate. Every other crate may depend on it.
//!
//! ## Status
//!
//! - [`slides_from_text`], which splits plain text into slides.
//! - A [`Presentation`] is a list of [`Item`]s (such as decks), each
//!   with its slides.
//! - The library: a [`LibraryDeck`] has a title, a category and
//!   slides; a whole [`Library`] is what `.oplib` files hold (ADR-0004).
//!   Slides are made of [`Element`]s (styled [`TextBox`]es and
//!   [`Rectangle`]s), laid out on a [`SlideSize`] chosen per presentation
//!   and per library deck (ADR-0005).
//!
//! ## Changing these types changes the file format
//!
//! [`Presentation`], [`Item`] and [`Slide`] are saved in `.opp` files, and
//! [`Library`] and [`LibraryDeck`] in `.oplib` files, with `postcard`, which
//! stores no field names (ADR-0004). Adding, removing or
//! reordering a field changes the format. Before 1.0 the format stays at
//! version 1 and older files simply don't open; from 1.0 on, bump the
//! format version and add code that converts older files (ADR-0004).

/// A hash of this crate's code, ignoring comments: equal only when two
/// programs were built with the same data types, so data one encoded with
/// `postcard` can be read by the other (ADR-0023). Worked out by
/// `build.rs`.
pub const DATA_FINGERPRINT: &str = include!(concat!(env!("OUT_DIR"), "/fingerprint.rs"));

mod color;
mod defaults;
mod designs;
mod display_split;
mod elements;
mod frame;
mod gradient;
mod library;
mod macros;
mod presentation;
mod slides;
mod stored_media;
mod tag;
mod text;
mod timers;
mod transitions;

pub use color::Color;
pub use defaults::{DEFAULT_FADE_MS, DEFAULT_FONT_FAMILY, MAX_FADE_MS};
pub use designs::{Design, HiddenKinds, PROP_TRANSITION, Prop, Screen, Theme};
pub use display_split::{DisplaySplit, MAX_SPLIT};
pub use elements::audio::AudioBox;
pub use elements::crop::Crop;
pub use elements::element::Element;
pub use elements::image::ImageBox;
pub use elements::line::{Line, LinePoint};
pub use elements::live_input::{InputDevice, LiveInputBox, LiveKind};
pub use elements::media::{images_used, media_used, videos_used};
pub use elements::shapes::{Ellipse, Outline, Rectangle, Shape, ShapeKind, StrokeStyle};
pub use elements::video::{Playback, VideoBox, VideoSkip, play_parts};
pub use frame::{Frame, SlideSize, normalized_rotation};
pub use gradient::Gradient;
pub use library::{DeckInfo, Library, LibraryDeck, duplicate_title, title_key};
pub use macros::blocks::{
    Block, BlockStack, Condition, ScreenChoice, TextValue, TimerCondition, Variable,
};
pub use macros::macro_definition::{Macro, MacroSymbol};
pub use macros::variables::{Input, Side, VariableKind, VariableValue};
pub use presentation::{Item, ItemKind, Presentation};
pub use slides::actions::{SlideAction, TimerAction};
pub use slides::labels::{SlideLabel, assign_preset_colors, section_starts};
pub use slides::slide::{Slide, slides_from_text};
pub use stored_media::{
    ImageId, ImageKind, MediaHasher, MediaId, MediaKind, MediaState, StoredImage, StoredMedia,
};
pub use tag::{Tag, retag_copies};
pub use text::effects::{LetterOutline, TextShadow};
pub use text::families::font_families_used;
pub use text::style::{TextAlignment, TextRaise, TextSpan, TextStyle, VerticalAlignment};
pub use text::text_box::{Clock, TextBox, TextSource};
pub use timers::{Timer, TimerCount};
pub use transitions::{Direction, Transition, TransitionKind};

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;

#[cfg(test)]
#[path = "../tests/unit/fingerprint.rs"]
mod fingerprint_tests;
