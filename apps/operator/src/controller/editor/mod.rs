//! The slide editor: the Edit tab (ADR-0006).
//!
//! It edits what the Show grid shows: the presentation, or the library deck
//! opened from the library. The slide in the center is drawn by
//! `slide-render` on the preview thread, so it looks exactly like the
//! projector; the UI draws element outlines, handles and, while typing, a
//! text field on top.
//!
//! Dragging and typing change the slide at once and redraw it, but the
//! change is only *committed* when the drag or the typing ends: then a
//! library deck is saved to the database, or the presentation is marked
//! unsaved and sent to the output engine (so a live slide updates).

pub(crate) mod adding;
pub(crate) mod colors;
pub(crate) mod config;
mod crop;
pub(crate) mod deck_settings;
mod dragging;
pub(crate) mod drawing;
pub(crate) mod edited_slide;
pub(crate) mod font_size;
pub(crate) mod fonts;
pub(crate) mod gradients;
pub(crate) mod layers;
pub(crate) mod line_points;
pub(crate) mod lines;
pub(crate) mod live;
pub(crate) mod live_text;
pub(crate) mod media;
pub(crate) mod moving;
pub(crate) mod opening;
pub(crate) mod outline;
pub(crate) mod resizing;
pub(crate) mod rotating;
pub(crate) mod selection;
mod slide_actions;
mod slide_transition;
mod snapping;
pub(crate) mod state;
pub(crate) mod stored_media;
pub(crate) mod text_editing;
pub(crate) mod text_effects;
pub(crate) mod text_source;
pub(crate) mod text_style;
pub(crate) mod toolbar;
mod typing;
