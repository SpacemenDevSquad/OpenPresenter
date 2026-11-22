//! # OpenPresenter operator app
//!
//! The window the operator works in: the song library, the editor, the
//! service playlist and the slide grid used to run the show live.
//!
//! It launches and controls the output engine through the `protocol` crate,
//! and never draws to the projectors itself.
//!
//! ## Status
//!
//! Placeholder (Phase 0): prints its name and exits. The operator window
//! arrives in **Phase 3** of `development_plan.md`.

fn main() {
    println!("OpenPresenter v{}", env!("CARGO_PKG_VERSION"));
}
