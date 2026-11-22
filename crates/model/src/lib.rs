//! # OpenPresenter model
//!
//! The plain data types everything else is built on: songs, slides,
//! sections, arrangements and (later) themes.
//!
//! ## Boundaries
//!
//! - **Pure data.** No file I/O, no rendering, no UI, no networking.
//! - Depends on no other OpenPresenter crate. Every other crate may depend on it.
//!
//! ## Status
//!
//! Placeholder (Phase 0). The first type, a text-only `Slide`, arrives in
//! **Phase 1** of `development_plan.md`.
