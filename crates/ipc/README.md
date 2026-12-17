# IPC

The local socket that the operator and the output engine talk over. Both programs use this crate, so connecting, reading and writing are written only once. The messages themselves are in `protocol`.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: how the two programs use it, and what other crates can use. |
| [`src/socket_name.rs`](src/socket_name.rs) | The socket's name on each system, kept separate for each user of the computer. |
| [`src/connection.rs`](src/connection.rs) | Waits for a connection, or makes one, and splits it into a reader and a writer. |
| [`src/lines.rs`](src/lines.rs) | Reads and writes one message per line, with a limit on how long a line can be. |
| [`src/error.rs`](src/error.rs) | What can go wrong. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
