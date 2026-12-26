# Network

OpenPresenter's server on the local network (ADR-0023). It serves the web remote's pages from the library's web-files folder (and downloads them from GitHub when asked), and lets remotes make an encrypted channel, pair as a Controller, move through slides and use the quick menu: pinned macros, props and timers. Controllers are sent the open playlist ahead, to draw the live slide themselves. It runs in the operator, only while networking is turned on.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what the server does, and what other crates can use. |
| [`src/server.rs`](src/server.rs) | Starts and stops the server, and passes on changes to hosting, the remote's settings and devices. |
| [`src/pages.rs`](src/pages.rs) | Serves the web-files folder while hosting the web remote; refuses every request, with no page, otherwise. |
| [`src/pairing.rs`](src/pairing.rs) | Who may pair, sign in and stay, for remotes and mirrors alike; why a device is refused; new secrets, and device names cleaned of hidden characters (20 characters at most). |
| [`src/event.rs`](src/event.rs) | What the server tells the operator: devices pairing (with their codes), paired, renamed, connecting, leaving and asking for something. |
| [`src/address.rs`](src/address.rs) | This computer's address on the local network. |
| [`src/error.rs`](src/error.rs) | Why the server couldn't start. |
| [`src/remote/mod.rs`](src/remote/mod.rs) | The Remote Controller settings and the actions remotes can ask for. |
| [`src/remote/messages.rs`](src/remote/messages.rs) | The sealed JSON messages remotes send and get back. |
| [`src/remote/controls.rs`](src/remote/controls.rs) | What Controllers see (slide buttons, the live slide, pinned macros, props, timers), and what each was last sent, to send only what changed. |
| [`src/remote/pictures.rs`](src/remote/pictures.rs) | Props' pictures as small JPEGs in base64. |
| [`src/remote/playlist.rs`](src/remote/playlist.rs) | The open playlist offered to Controllers as named pieces with their sizes, and each piece sealed and sent when asked for. |
| [`src/remote/connection.rs`](src/remote/connection.rs) | One remote's WebSocket: its channel, pairing or signing in, and its requests until it leaves. |
| [`src/remote/secure/mod.rs`](src/remote/secure/mod.rs) | The encrypted channel, and hex. |
| [`src/remote/secure/identity.rs`](src/remote/secure/identity.rs) | OpenPresenter's long-term signing key, saved by the operator. |
| [`src/remote/secure/handshake.rs`](src/remote/secure/handshake.rs) | OpenPresenter's side of making a connection's channel. |
| [`src/remote/secure/keys.rs`](src/remote/secure/keys.rs) | The hashes, keys and pairing code both ends compute alike (the web remote's `ts/secure/keys.ts`). |
| [`src/remote/secure/channel.rs`](src/remote/secure/channel.rs) | Sealing and opening messages, in order. |
| [`src/web_remote/mod.rs`](src/web_remote/mod.rs) | The web remote's files, and what can go wrong fetching them. |
| [`src/web_remote/releases.rs`](src/web_remote/releases.rs) | Finds the newest release on GitHub (pre-releases only if asked) and downloads its zip. |
| [`src/web_remote/installing.rs`](src/web_remote/installing.rs) | Unpacks a release into the web-files folder in place of the old one, reads the version there and the oldest browsers it works in, and deletes it. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. The server's and remotes' run on a real port on this computer, with a test remote that makes the channel as the web remote does (`tests/unit/remote/client.rs`); the real download from GitHub only with `OPENPRESENTER_WEB_REMOTE_DOWNLOAD` set. |
