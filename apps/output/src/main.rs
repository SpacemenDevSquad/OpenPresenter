//! # OpenPresenter output engine
//!
//! The process that puts content on screens: one fullscreen window per
//! display, all sharing one GPU device.
//!
//! It runs separately from the operator app so that the projector keeps
//! showing the current slide even if the operator UI crashes. It takes
//! instructions only through the `protocol` crate.
//!
//! ## Status
//!
//! Placeholder (Phase 0): prints its name and exits. Real output arrives in
//! **Phase 1** of `development_plan.md`.

fn main() {
    println!("OpenPresenter output engine v{}", env!("CARGO_PKG_VERSION"));
}
