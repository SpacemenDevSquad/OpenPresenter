# Network

OpenPresenter's server on the local network (ADR-0023). It serves the web remote's pages from the library's web-files folder (and downloads them from GitHub when asked), and lets paired remotes ask for the next or previous slide, black or clear. It runs in the operator, only while networking is turned on.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what the server does, and what other crates can use. |
| [`src/server.rs`](src/server.rs) | Starts and stops the server, and passes on changes to hosting, the remote's settings and devices. |
| [`src/pages.rs`](src/pages.rs) | Serves the web-files folder while hosting the web remote, or a page saying it isn't installed or isn't hosted. |
| [`src/event.rs`](src/event.rs) | What the server tells the operator: devices pairing, connecting, leaving and asking for something. |
| [`src/address.rs`](src/address.rs) | This computer's address on the local network. |
| [`src/error.rs`](src/error.rs) | Why the server couldn't start. |
| [`src/remote/mod.rs`](src/remote/mod.rs) | The remote's settings and the actions remotes can ask for. |
| [`src/remote/messages.rs`](src/remote/messages.rs) | The JSON messages remotes send and get back. |
| [`src/remote/pairing.rs`](src/remote/pairing.rs) | Who may pair, sign in and stay; new keys and tidy device names. |
| [`src/remote/connection.rs`](src/remote/connection.rs) | One remote's WebSocket, from signing in until it leaves. |
| [`src/web_remote/mod.rs`](src/web_remote/mod.rs) | The web remote's files, and what can go wrong fetching them. |
| [`src/web_remote/releases.rs`](src/web_remote/releases.rs) | Finds the newest release on GitHub (pre-releases only if asked) and downloads its zip. |
| [`src/web_remote/installing.rs`](src/web_remote/installing.rs) | Unpacks a release into the web-files folder in place of the old one, reads the version there, and deletes it. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. The server's run on a real port on this computer; the real download from GitHub only with `OPENPRESENTER_WEB_REMOTE_DOWNLOAD` set. |
