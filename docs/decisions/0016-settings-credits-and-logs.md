# 0016 — Settings, Credits and logs

- **Status:** Accepted

## Decision

**Settings** has four parts: **Configuration** (one page to scroll, its sections as jump points), **Connections** (Displays), **Hotkeys** and **Credits**.

**The search bar** above them finds a setting by name, or a command's key, from a list in `src/settings_search/entries.rs`. Each setting found is wrapped in a `Findable` with the same key, which a test checks for every entry: going to one opens its page and scrolls it into view by where the `Findable` is, then highlights it for a moment. A new setting gets an entry and a `Findable`.

**Credits** (`apps/operator/src/credits.rs`) lists the main projects OpenPresenter uses, with license and link, including the ones that aren't crates. Tools used only for tests or building are left out. Update it whenever a dependency is added or removed.

**Logs** (`crates/logs`). Each launch of each program writes its own file in the system's logs folder: `~/Library/Logs/OpenPresenter`, `%LOCALAPPDATA%\OpenPresenter\Logs` or `~/.local/state/openpresenter/logs`. The last 10 are kept, and the last 10 crash files.

- A panic writes a crash file. Any other crash is found at the next start by a marker file that a normal end removes; the crash file then repeats the last 40 log lines.
- The operator says so once at its next start. **Nothing is ever uploaded.**
- Settings → Maintenance → Developer shows the size, opens and purges the folder, and turns on detailed logs from the next start.

## Why not

- **All 550 packages in Credits:** the owner chose the main ones.
- **`tracing-appender`:** a dependency for rolling logs by day, which isn't what we want.

## Watch out

- Release builds are stripped, so a crash file shows addresses, not function names.
- A forced quit counts as a crash.
