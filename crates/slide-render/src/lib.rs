//! # OpenPresenter slide renderer
//!
//! Turns a slide into an RGBA image.
//!
//! This is the heart of OpenPresenter's speed strategy: **draw once, show many
//! times.** Each slide is laid out and drawn a single time on the CPU. The
//! output engine uploads the result to the GPU and simply displays (or
//! crossfades) the cached texture after that. The operator window shows
//! scaled-down copies of the same images as previews.
//!
//! ## Boundaries
//!
//! - Input: `model` types. Output: an image buffer.
//! - No windowing, no GPU, no UI. This keeps it fast to test with snapshot
//!   tests (render to PNG, compare against a known-good copy).
//!
//! ## Status
//!
//! Placeholder (Phase 0). Text layout and drawing arrive in **Phase 1** of
//! `development_plan.md`.
