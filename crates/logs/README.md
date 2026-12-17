# Logs

Writes the log files and crash files of both programs, and keeps only the newest ones. They stay on the computer and are never uploaded.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: which files there are, and what other crates can use. |
| [`src/log_file.rs`](src/log_file.rs) | Starts the log of this run, and deletes the oldest ones. |
| [`src/log_folder.rs`](src/log_folder.rs) | Where the logs are on each system, and how the files are named. |
| [`src/crashes.rs`](src/crashes.rs) | Writes a crash file when a program fails, and notices when the last run ended without closing. |
| [`src/purge.rs`](src/purge.rs) | Tells how much room the logs take, and deletes the ones not in use. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
