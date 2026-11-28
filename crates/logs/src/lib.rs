//! # Logs
//!
//! OpenPresenter's log files and crash files, kept on this computer and
//! never uploaded (ADR-0090). Both programs call [`start`] first: it logs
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

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// How many launches' logs, and how many crash files, are kept per program.
pub const KEEP: usize = 10;

const LOG_SUFFIX: &str = ".log";
const CRASH_SUFFIX: &str = "_crash.txt";
const RUNNING_SUFFIX: &str = ".running";
/// How much of an unexpectedly ended run's log its crash file repeats.
const TAIL_LINES: usize = 40;

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(target_os = "macos")]
pub fn folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Logs/OpenPresenter"))
}

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(target_os = "windows")]
pub fn folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(local).join("OpenPresenter").join("Logs"))
}

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_STATE_HOME if set and absolute, else
    // ~/.local/state.
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".local/state"))
        })?;
    Some(base.join("openpresenter").join("logs"))
}

/// What [`start`] set up for this launch.
#[derive(Debug)]
pub struct Logging {
    program: &'static str,
    version: &'static str,
    folder: Option<PathBuf>,
    file: Option<PathBuf>,
    running: Option<PathBuf>,
}

impl Logging {
    /// This launch's log file, if it could be made.
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// Notes that this program is running, until this value is dropped at a
    /// normal end. If the previous run's note is still there, that run ended
    /// without closing normally: unless a panic already wrote a crash file
    /// for it, one is written now, with the end of that run's log.
    ///
    /// Call it once the program knows it is the one running (the output
    /// engine exits at once if another is running already).
    pub fn mark_running(&mut self) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let marker = folder.join(format!("{}{RUNNING_SUFFIX}", self.program));
        note_unexpected_end(&folder, self.program, self.version, &marker);
        let log_name = self
            .file
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        match fs::write(&marker, log_name) {
            Ok(()) => self.running = Some(marker),
            Err(error) => tracing::warn!(%error, "couldn't note that the program is running"),
        }
    }
}

impl Drop for Logging {
    /// A normal end: the "running" note goes.
    fn drop(&mut self) {
        if let Some(marker) = self.running.take() {
            let _ = fs::remove_file(marker);
        }
    }
}

/// Starts logging for `program` (`"operator"` or `"output"`, version
/// `version`, which log and crash files name): to the
/// terminal and to this launch's log file. Messages from `own_targets` (the
/// program's crates) are kept from info level up, or debug with `debug`;
/// other libraries' from warnings up, since their detail is huge. Older
/// logs beyond the last [`KEEP`] launches are deleted, and a panic from now
/// on writes a crash file.
///
/// Logging to the file is skipped (with a warning) if the folder can't be
/// written; the program runs either way.
pub fn start(
    program: &'static str,
    version: &'static str,
    debug: bool,
    own_targets: &[&'static str],
) -> Logging {
    use tracing_subscriber::filter::Targets;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let folder = folder();
    let mut problem = None;
    if let Some(folder) = &folder
        && let Err(error) = fs::create_dir_all(folder)
    {
        problem = Some(format!("couldn't make the logs folder: {error}"));
    }
    let opened = folder
        .as_deref()
        .filter(|_| problem.is_none())
        .and_then(|folder| {
            prune(folder, &format!("_{program}{LOG_SUFFIX}"), KEEP - 1);
            prune(folder, &format!("_{program}{CRASH_SUFFIX}"), KEEP);
            match create_log_file(folder, program) {
                Ok(opened) => Some(opened),
                Err(error) => {
                    problem = Some(format!("couldn't make a log file: {error}"));
                    None
                }
            }
        });
    let (file_path, file) = match opened {
        Some((path, file)) => (Some(path), Some(file)),
        None => (None, None),
    };

    let level = if debug {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };
    let mut filter = Targets::new().with_default(tracing::Level::WARN);
    for target in own_targets {
        filter = filter.with_target(*target, level);
    }
    let file_layer = file.map(|file| {
        tracing_subscriber::fmt::layer()
            .with_timer(LocalTime)
            .with_target(false)
            .with_ansi(false)
            .with_writer(Mutex::new(file))
    });
    // Fails only if logging was started already (in tests); that one stays.
    let _ = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_timer(LocalTime)
                .with_target(false)
                .with_writer(std::io::stderr),
        )
        .with(file_layer)
        .with(filter)
        .try_init();

    if let Some(problem) = problem {
        tracing::warn!("{problem}; logging to the terminal only");
    }
    if let Some(folder) = &folder {
        install_panic_hook(program, version, folder.clone(), file_path.clone());
    }
    tracing::info!("OpenPresenter {program} {version}");
    Logging {
        program,
        version,
        folder,
        file: file_path,
        running: None,
    }
}

/// The crash files written after `seen` (a crash file's name, or `None` for
/// all), oldest first, as names. The operator shows a notice for new ones.
pub fn crashes_since(seen: Option<&str>) -> Vec<String> {
    folder()
        .map(|folder| crashes_in(&folder, seen))
        .unwrap_or_default()
}

/// How many bytes the logs folder holds.
pub fn size() -> u64 {
    let Some(folder) = folder() else {
        return 0;
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
        .sum()
}

/// Deletes every log and crash file except the logs being written now: this
/// program's own and the newest output engine log. Returns how many were
/// deleted. A file that can't be deleted (one still open, on Windows) is
/// left.
pub fn purge() -> std::io::Result<usize> {
    let Some(folder) = folder() else {
        return Ok(0);
    };
    let own = CRASH_PLACE.get().and_then(|(_, _, _, log)| log.as_deref());
    let in_use_output = newest(&folder, &format!("_output{LOG_SUFFIX}"));
    purge_in(&folder, &[own, in_use_output.as_deref()])
}

/// Makes this launch's log file, named by the local time (with `-2`, `-3`…
/// if a launch in the same second has that name).
fn create_log_file(folder: &Path, program: &str) -> std::io::Result<(PathBuf, fs::File)> {
    let stamp = time_stamp();
    let mut attempt = 1;
    loop {
        let name = if attempt == 1 {
            format!("{stamp}_{program}{LOG_SUFFIX}")
        } else {
            format!("{stamp}-{attempt}_{program}{LOG_SUFFIX}")
        };
        let path = folder.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// Log lines' times in local time, like the file names (the default is UTC):
/// `2026-11-27 19:05:03.123`.
struct LocalTime;

impl tracing_subscriber::fmt::time::FormatTime for LocalTime {
    fn format_time(
        &self,
        writer: &mut tracing_subscriber::fmt::format::Writer<'_>,
    ) -> std::fmt::Result {
        write!(
            writer,
            "{}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f")
        )
    }
}

/// The local time as used in file names: `2026-11-27_19-05-03`.
fn time_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string()
}

/// The names in `folder` ending in `suffix`, oldest first.
fn names_ending(folder: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(suffix))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Keeps the newest `keep` files ending in `suffix`; deletes the rest.
fn prune(folder: &Path, suffix: &str, keep: usize) {
    let names = names_ending(folder, suffix);
    let extra = names.len().saturating_sub(keep);
    for name in &names[..extra] {
        let _ = fs::remove_file(folder.join(name));
    }
}

/// The newest file ending in `suffix`.
fn newest(folder: &Path, suffix: &str) -> Option<PathBuf> {
    names_ending(folder, suffix)
        .pop()
        .map(|name| folder.join(name))
}

fn crashes_in(folder: &Path, seen: Option<&str>) -> Vec<String> {
    names_ending(folder, CRASH_SUFFIX)
        .into_iter()
        .filter(|name| seen.is_none_or(|seen| name.as_str() > seen))
        .collect()
}

fn purge_in(folder: &Path, keep: &[Option<&Path>]) -> std::io::Result<usize> {
    let mut removed = 0;
    for entry in fs::read_dir(folder)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let ours = name.ends_with(LOG_SUFFIX) || name.ends_with(CRASH_SUFFIX);
        let in_use = keep.iter().flatten().any(|kept| *kept == path);
        if ours && !in_use && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// If `marker` from a previous run is still there, that run didn't end
/// normally. Writes a crash file for it unless a panic did already.
fn note_unexpected_end(folder: &Path, program: &str, version: &str, marker: &Path) {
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
/// [`start`].
static CRASH_PLACE: OnceLock<(&'static str, &'static str, PathBuf, Option<PathBuf>)> =
    OnceLock::new();

/// On a panic: a crash file with what happened, where, and the call stack;
/// then Rust's usual message on the terminal.
fn install_panic_hook(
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
mod tests {
    use super::*;

    /// An empty folder of the test's own.
    fn test_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("op-logs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the test folder can be made");
        folder
    }

    fn touch(folder: &Path, name: &str, text: &str) {
        fs::write(folder.join(name), text).expect("the test file can be written");
    }

    #[test]
    fn pruning_keeps_the_newest_of_one_program() {
        let folder = test_folder("prune");
        for second in 0..5 {
            touch(
                &folder,
                &format!("2026-11-27_10-00-0{second}_operator.log"),
                "",
            );
        }
        touch(&folder, "2026-11-27_09-00-00_output.log", "");
        prune(&folder, "_operator.log", 2);
        let left = names_ending(&folder, ".log");
        assert_eq!(
            left,
            [
                "2026-11-27_09-00-00_output.log",
                "2026-11-27_10-00-03_operator.log",
                "2026-11-27_10-00-04_operator.log",
            ]
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn log_files_in_the_same_second_get_their_own_names() {
        let folder = test_folder("names");
        let (first, _) = create_log_file(&folder, "output").expect("made");
        let (second, _) = create_log_file(&folder, "output").expect("made");
        assert_ne!(first, second);
        for path in [&first, &second] {
            let name = path
                .file_name()
                .expect("named")
                .to_string_lossy()
                .into_owned();
            assert!(name.ends_with("_output.log"), "{name}");
        }
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_unexpected_end_writes_a_crash_file_with_the_logs_end() {
        let folder = test_folder("unexpected");
        let log: String = (1..=50).map(|line| format!("line {line}\n")).collect();
        touch(&folder, "2026-11-27_10-00-00_operator.log", &log);
        let marker = folder.join("operator.running");
        touch(
            &folder,
            "operator.running",
            "2026-11-27_10-00-00_operator.log",
        );
        note_unexpected_end(&folder, "operator", "1.2.0", &marker);
        let crashes = crashes_in(&folder, None);
        assert_eq!(crashes.len(), 1);
        let report = fs::read_to_string(folder.join(&crashes[0])).expect("readable");
        assert!(report.contains("ended without closing normally"));
        assert!(report.contains("operator 1.2.0"), "names the version");
        assert!(report.contains("line 50"));
        assert!(report.contains("line 11"));
        assert!(!report.contains("line 10\n"), "only the last 40 lines");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_panic_already_reported_is_not_reported_twice() {
        let folder = test_folder("panicked");
        let marker = folder.join("output.running");
        touch(&folder, "output.running", "");
        touch(&folder, "2026-11-27_10-00-00_output_crash.txt", "panicked");
        note_unexpected_end(&folder, "output", "1.2.0", &marker);
        assert_eq!(crashes_in(&folder, None).len(), 1);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_normal_end_leaves_nothing_to_report() {
        let folder = test_folder("normal");
        note_unexpected_end(
            &folder,
            "operator",
            "1.2.0",
            &folder.join("operator.running"),
        );
        assert!(crashes_in(&folder, None).is_empty());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn crashes_since_lists_only_newer_ones_of_both_programs() {
        let folder = test_folder("since");
        touch(&folder, "2026-11-27_10-00-00_operator_crash.txt", "");
        touch(&folder, "2026-11-27_11-00-00_output_crash.txt", "");
        touch(&folder, "2026-11-27_12-00-00_operator_crash.txt", "");
        assert_eq!(crashes_in(&folder, None).len(), 3);
        assert_eq!(
            crashes_in(&folder, Some("2026-11-27_10-00-00_operator_crash.txt")),
            [
                "2026-11-27_11-00-00_output_crash.txt",
                "2026-11-27_12-00-00_operator_crash.txt",
            ]
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn purging_keeps_the_logs_in_use_and_other_files() {
        let folder = test_folder("purge");
        touch(&folder, "2026-11-27_10-00-00_operator.log", "");
        touch(&folder, "2026-11-27_11-00-00_operator.log", "");
        touch(&folder, "2026-11-27_11-00-00_output.log", "");
        touch(&folder, "2026-11-27_10-30-00_output_crash.txt", "");
        touch(&folder, "operator.running", "");
        let own = folder.join("2026-11-27_11-00-00_operator.log");
        let output = newest(&folder, "_output.log");
        let removed = purge_in(&folder, &[Some(&own), output.as_deref()]).expect("purged");
        assert_eq!(removed, 2);
        assert!(own.exists());
        assert!(folder.join("2026-11-27_11-00-00_output.log").exists());
        assert!(folder.join("operator.running").exists());
        let _ = fs::remove_dir_all(&folder);
    }
}
