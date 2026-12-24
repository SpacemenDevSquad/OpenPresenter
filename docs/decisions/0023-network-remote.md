# 0023 — The network server and remotes

- **Status:** Accepted

## Decision

**OpenPresenter serves its own remote.** A small server in `crates/network` (tokio, axum, tower-http) hands browsers on the local network the files in the library's `web-files` folder, beside `media`, and talks to remotes over a WebSocket at `/socket/remote`. Browsers get the pages only while **Host Web Remote** is on and the remote is downloaded; otherwise every request gets an empty 404, since the server has no pages of its own. The WebSocket works either way, for remotes that aren't web pages.

- **Plain HTTP, served by OpenPresenter.** Safari, iOS and Firefox won't let a page served over HTTPS from the internet open an `http://` or `ws://` connection to a computer on the local network, so a remote hosted elsewhere couldn't reach OpenPresenter. Anyone can still host the same files themselves for people to download.
- **Off unless turned on.** Nothing listens, and no threads run, until networking is turned on. The server runs in the operator on two threads of its own; the output engine never depends on it, and it changes nothing that the operator doesn't also do from a key press.
- **An async runtime**, rather than a thread per connection, because the same server will later carry pictures, displays and live video in both directions.
- The port is taken before `Server::start` returns, so a port already in use is reported straight away (`NetworkError::PortTaken`). Stopping waits up to a second for connections to close, so the port is free again for the next start.

**The Web Remote is downloaded from GitHub**, from the releases of [OpenPresenter-Remote-Web](https://github.com/SpacemenDevSquad/OpenPresenter-Remote-Web), only when the user clicks Download or Check for Updates, or a minute after launch with **Check for updates on launch** on (it then asks before downloading).

- Each release carries `openpresenter-remote-web.zip`, the contents of the remote's build with `index.html` and `version.json` at the top. The list of releases is read, rather than the fixed "latest" address, so **Include pre-releases** can offer those too. Drafts never count.
- The zip is unpacked beside `web-files` and swapped in only once it is all there, so a cut-short download leaves the old remote working. Names leaving the folder are refused, and so is anything unpacking past 64 MB.
- `version.json` says which version is installed; a newer one (semantic versioning, as for app updates) replaces it. Open remotes notice the new `version.json` within seconds and reload.
- Downloading and unpacking fill the top bar's downloads bar, shared with Bible translations (0022): downloading most of it, unpacking the rest, so it never goes back.
- Host Web Remote and Check for updates on launch can't be turned on until the remote is downloaded, and deleting it turns hosting off.
- The download is HTTPS from GitHub, which keeps it intact on the way; it isn't signed like app updates (0018), so it is trusted as far as the repository is.

**Devices pair once, then sign in with a key.** The first message on a remote's WebSocket is JSON with a `type`:

- `pair` with the password and a name: allowed only while the remote is on, new devices are allowed and a password is set. The answer is `paired` with a key: 32 random bytes (getrandom), as hex. A wrong password waits a second before `refused`, so passwords can't be tried quickly.
- `hello` with that key: `welcome` while the remote is on and the device is still paired. Changing the password signs nobody out.
- Then `next`, `previous`, `black` and `clear`. The operator does what its own keys do: Next and Previous, and black on or off.
- Turning the remote off, or removing a device, sends `refused` with a reason and closes the connection.
- Devices are known by their key, not their address: phones change MAC addresses for privacy, and the server only sees IP addresses.

**The operator keeps the devices** in the library's `remote_devices` table (0004): name, key, when it paired and when it was last seen. The key is plain text, like the remote's password and the YouVersion key in settings, so backups have them. The server keeps only the keys, in memory, and tells the operator what happens through events.

**Settings → Connections** is one page to scroll through: Displays, Networking and Remote Control, with a sidebar link to each.

- **Networking** has the switch and the port: 8543 until another from 1024 to 65535 is typed. The port can't change while listening. The switch is remembered: left on, the next launch starts the server again, on a thread of its own after the window is up. A port in use turns the switch off and says so.
- **Remote Control** has its own switch, "Allow new devices", the password (shown as typed, like the YouVersion key) and the paired devices, each renamed in place or removed. Connected ones say so.
- With no password set, no device can pair.

## Why not

- **A remote hosted on the internet:** browsers block it from reaching the local network (above).
- **Flask or another separate web server:** another program to install and start, with no way to send commands but the protocol socket.
- **A thread per connection (tungstenite alone):** fine for a few remotes, but not for video later.
- **MAC addresses:** a browser can't read them, and phones change them.

## Watch out

- Plain HTTP means the password and keys cross the local network unencrypted. Churches on a shared network should keep new devices off once their remotes are paired.
- Some systems ask the first time OpenPresenter listens (the macOS and Windows firewalls).
