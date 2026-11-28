# 0090 — Log files and crash logs

- **Status:** Accepted
- **Date:** 2026-11-27
- **Phase:** 12

## Context

Phase 12 includes local crash logs. Until now both programs logged only to the terminal; the output engine's went to `openpresenter-output.log` in the temporary folder, overwritten at every start. An installed app has no terminal, so when something goes wrong at a church there was nothing to look at. The owner also wants a **Logging** section in Settings → Configuration showing how much space logs take, purging them and opening their folder.

## Decision

- A small crate, **`crates/logs`**, used by both programs (no new outside dependency: `tracing-subscriber` and `chrono` were already used). Each launch logs to the terminal and to a file of its own, in the system's logs folder: `~/Library/Logs/OpenPresenter` on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on Windows, `~/.local/state/openpresenter/logs` on Linux (`$XDG_STATE_HOME`). Files are named by local time and program (`2026-11-27_19-05-03_operator.log`), so they sort by time; log lines use local time too.
- **Kept:** the last 10 launches' logs and the last 10 crash files per program; older ones are deleted when a program starts.
- **Crash files:** a panic writes `…_operator_crash.txt` (or `_output_`) with the version, system, thread, message, place and call stack. A crash a panic handler can't see (in a system library or driver, a forced quit, the power going off) is found at the next start: each program leaves `operator.running` (or `output.running`) while it runs and removes it at a normal end. If it's still there, a crash file says the run didn't close normally and repeats the last 40 lines of its log. The output engine notes this only once it knows it is the one running.
- **After a crash**, the operator shows a short notice at its next start ("OpenPresenter closed unexpectedly. A crash log was saved on this computer.", with **Open Logs Folder** and **OK**), once per crash; the newest crash shown is remembered in the settings (`logging.crash_seen`). Nothing is ever uploaded.
- **Settings → Configuration → Logging:** how much the logs take; **Detailed logs** (the `--debug` level, saved as `logging.detailed`, used from the next start, and passed to the output engine as `--debug`); **Open Logs Folder**; **Purge Logs…**, which after asking deletes every log and crash file except the logs being written now.
- The operator no longer sends the output engine's terminal output to a file: the engine writes its own log.

## Alternatives considered

- **tracing-appender** for files: a new dependency, for rolling by day, which isn't the shape wanted (per launch).
- **Keeping logs up to a size, or until purged:** the owner chose the last 10 launches.
- **Logs with OpenPresenter's data** (`Application Support`): the system logs folder is where each OS's tools look.
- **Sending crash reports:** never; no network calls (CLAUDE.md).

## Consequences

- Release builds have their symbols stripped (`strip = true`), so a crash file's call stack shows addresses rather than function names. Keeping the symbols aside to read such stacks is separate work.
- Startup cost, measured on an Apple Silicon Mac: starting logging (folder, pruning, the file) about 0.3 ms; reading the Detailed logs setting before the window opens about 1 ms (3 ms the first time).
- A forced quit counts as "closed unexpectedly", which is true but not a bug.
- Log lines are written to the file as they happen, so the end of a log is there even after a crash. Nothing logs per frame, so this costs nothing while showing slides.
