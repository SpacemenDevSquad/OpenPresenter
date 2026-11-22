//! # OpenPresenter library
//!
//! Reads and writes the user's song library.
//!
//! Songs are stored as plain, human-readable files, one per song, in a folder
//! the user chooses. A SQLite index sits beside them so the app can start
//! instantly and search as you type. The index can always be rebuilt from the
//! files, so deleting it never loses data. There is no cloud sync.
//!
//! ## Boundaries
//!
//! - Converts between files on disk and `model` types.
//! - No UI, no rendering. Long-running work (indexing, imports) must never run
//!   on a render thread.
//!
//! ## Status
//!
//! Placeholder (Phase 0). The library arrives in **Phase 4** of
//! `development_plan.md`.
