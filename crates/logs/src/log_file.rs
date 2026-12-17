//! Writing the log of this run.

use crate::crashes::{install_panic_hook, note_unexpected_end};
use crate::log_folder::{
    CRASH_SUFFIX, LOG_SUFFIX, RUNNING_SUFFIX, folder, names_ending, time_stamp,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How many launches' logs, and how many crash files, are kept per program.
pub const KEEP: usize = 10;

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

/// Keeps the newest `keep` files ending in `suffix`; deletes the rest.
fn prune(folder: &Path, suffix: &str, keep: usize) {
    let names = names_ending(folder, suffix);
    let extra = names.len().saturating_sub(keep);
    for name in &names[..extra] {
        let _ = fs::remove_file(folder.join(name));
    }
}

#[cfg(test)]
#[path = "../tests/unit/log_file.rs"]
mod tests;
