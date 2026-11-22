//! # OpenPresenter protocol
//!
//! The one shared language spoken between OpenPresenter processes.
//!
//! The operator app and the output engine run as **separate processes** and
//! talk only through the types defined here: `Command`s go to the output
//! engine ("go to slide 4", "clear", "black"), and `Event`s come back ("slide
//! changed", "display connected"). A future network remote will speak this
//! same protocol, so every command must make sense coming from another device.
//!
//! ## Boundaries
//!
//! - Depends on nothing internal except, eventually, `model`.
//! - No I/O, no transport code. Sockets live in the apps that use them.
//! - Every change to a message is versioned (see `CLAUDE.md` → Rule 3).
//!
//! ## Status
//!
//! Placeholder (Phase 0). The `Command` and `Event` types arrive in
//! **Phase 3** of `development_plan.md`.
