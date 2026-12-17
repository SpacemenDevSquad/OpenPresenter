//! Crash files.

use crate::log_folder::{CRASH_SUFFIX, folder, names_ending, time_stamp};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

/// How much of an unexpectedly ended run's log its crash file repeats.
const TAIL_LINES: usize = 40;

/// The crash files written after `seen` (a crash file's name, or `None` for
/// all), oldest first, as names. The operator shows a notice for new ones.
pub fn crashes_since(seen: Option<&str>) -> Vec<String> {
    folder()
        .map(|folder| crashes_in(&folder, seen))
        .unwrap_or_default()
}

fn crashes_in(folder: &Path, seen: Option<&str>) -> Vec<String> {
    names_ending(folder, CRASH_SUFFIX)
        .into_iter()
        .filter(|name| seen.is_none_or(|seen| name.as_str() > seen))
        .collect()
}

/// If `marker` from a previous run is still there, that run didn't end
/// normally. Writes a crash file for it unless a panic did already.
pub(crate) fn note_unexpected_end(folder: &Path, program: &str, version: &str, marker: &Path) {
    let Ok(log_name) = fs::read_to_string(marker) else {
        return;
    };
    let marked = fs::metadata(marker)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let panicked = names_ending(folder, &format!("_{program}{CRASH_SUFFIX}"))
        .iter()
        .filter_map(|name| fs::metadata(folder.join(name)).ok()?.modified().ok())
        .any(|written| written >= marked);
    if panicked {
        return;
    }
    let log_name = log_name.trim();
    let tail = if log_name.is_empty() {
        String::new()
    } else {
        fs::read_to_string(folder.join(log_name))
            .map(|log| last_lines(&log, TAIL_LINES))
            .unwrap_or_default()
    };
    let report = format!(
        "OpenPresenter {program} {version}: the previous run ended without closing normally.\n\
         This happens after a crash in a system library or driver, a forced quit, or the \
         computer turning off.\n\
         Noticed: {now}\n\
         Log: {log_name}\n\n\
         The end of its log:\n{tail}",
        now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
    );
    write_crash_file(folder, program, &report);
}

/// The last `count` lines of `text`.
fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    let mut tail = lines[start..].join("\n");
    tail.push('\n');
    tail
}

fn write_crash_file(folder: &Path, program: &str, report: &str) -> Option<PathBuf> {
    let path = folder.join(format!("{}_{program}{CRASH_SUFFIX}", time_stamp()));
    let written = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(report.as_bytes()));
    written.ok().map(|()| path)
}

/// Where a panic's crash file goes, and this launch's log: set once, by
/// [`start`](crate::log_file::start).
pub(crate) static CRASH_PLACE: OnceLock<(&'static str, &'static str, PathBuf, Option<PathBuf>)> =
    OnceLock::new();

/// On a panic: a crash file with what happened, where, and the call stack;
/// then Rust's usual message on the terminal.
pub(crate) fn install_panic_hook(
    program: &'static str,
    version: &'static str,
    folder: PathBuf,
    log: Option<PathBuf>,
) {
    if CRASH_PLACE.set((program, version, folder, log)).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some((program, version, folder, log)) = CRASH_PLACE.get() {
            let message = info
                .payload()
                .downcast_ref::<&str>()
                .map(|text| (*text).to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "(no message)".to_string());
            let place = info
                .location()
                .map(|location| location.to_string())
                .unwrap_or_else(|| "an unknown place".to_string());
            let thread = std::thread::current()
                .name()
                .unwrap_or("unnamed")
                .to_string();
            tracing::error!(%thread, %place, "panicked: {message}");
            let report = format!(
                "OpenPresenter {program} {version} crashed.\n\
                 When: {now}\n\
                 System: {os} {arch}\n\
                 Thread: {thread}\n\
                 What happened: {message}\n\
                 Where: {place}\n\
                 Log: {log}\n\n\
                 Call stack:\n{stack}\n",
                now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                os = std::env::consts::OS,
                arch = std::env::consts::ARCH,
                log = log
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "(none)".to_string()),
                stack = std::backtrace::Backtrace::force_capture(),
            );
            write_crash_file(folder, program, &report);
        }
        previous(info);
    }));
}

#[cfg(test)]
#[path = "../tests/unit/crashes.rs"]
mod tests;
