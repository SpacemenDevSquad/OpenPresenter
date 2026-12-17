//! # Logs
//!
//! OpenPresenter's log files and crash files, kept on this computer and
//! never uploaded (ADR-0016). Both programs call [`start`] first: it logs
//! to the terminal and to a file of this launch's own in the system's logs
//! folder ([`folder`]), keeps the last [`KEEP`] launches' logs, and writes
//! a crash file if the program panics. [`Logging::mark_running`] also
//! notices a previous run that ended without closing normally (a crash in a
//! system library or driver, a forced quit, the power going off), which no
//! panic handler sees.
//!
//! The files are named so they sort by time, for both programs together:
//!
//! - `2026-11-27_19-05-03_operator.log`: one launch's log.
//! - `2026-11-27_19-05-03_operator_crash.txt`: what is known about a crash.
//! - `operator.running`: there while the program runs; holds its log's name.
//!
//! No I/O happens here per frame: the programs don't log in the frame path.

mod crashes;
mod log_file;
mod log_folder;
mod purge;

pub use crashes::crashes_since;
pub use log_file::{KEEP, Logging, start};
pub use log_folder::folder;
pub use purge::{purge, size};

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
