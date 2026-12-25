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
- `version.json` says which version is installed; a newer one (semantic versioning, as for app updates) replaces it. It also says the oldest browsers the build works in (`"browsers": {"chrome": "90", …}`), which Networking lists under Web Remote, so a build that needs newer browsers says so without a change here. Only short lowercase names and versions of digits and dots are shown. Open remotes notice the new `version.json` within seconds and reload.
- Downloading and unpacking fill the top bar's downloads bar, shared with Bible translations (0022): downloading most of it, unpacking the rest, so it never goes back.
- Host Web Remote and Check for updates on launch can't be turned on until the remote is downloaded, and deleting it turns hosting off.
- The download is HTTPS from GitHub, which keeps it intact on the way; it isn't signed like app updates (0018), so it is trusted as far as the repository is.

**Every connection is encrypted, by the remote itself.** The pages arrive over plain HTTP, so their WebSocket makes its own channel (`remote/secure/`; the web remote's `ts/secure/` does the same, and a test checks both give the same bytes):

1. The device sends a hash of a fresh X25519 public key (a commitment).
2. OpenPresenter answers with its own fresh public key, its long-term Ed25519 public key, and its signature over both.
3. The device checks the signature, then shows the key it committed to.
4. Both agree on a secret and draw from it, with HKDF-SHA256 over a hash of everything exchanged: a ChaCha20-Poly1305 key for each direction (nonces count messages, so one replayed or reordered fails), and a six-digit **pairing code**.

From then on every message is sealed binary JSON. The keys are new for each connection and never stored.

- **The code catches someone in the middle at pairing.** They would agree on a different secret with each end, so the two screens would show different codes. The commitment stops them trying key after key until the codes match.
- **The signing key catches them after.** A paired device remembers OpenPresenter's public key and refuses any other ("Different OpenPresenter", then Pair Again). The operator makes the key the first time networking starts and keeps it in settings (`remote.identity`).
- The signing key, the device secrets and the password stay plain in the library, so backups have them.
- Libraries: ring in OpenPresenter (already built for HTTPS), and @noble/curves, @noble/hashes and @noble/ciphers in the web remote. The browser's own `crypto.subtle` needs HTTPS.

**Devices pair once as a Controller, then sign in with a secret.** Inside the channel:

- OpenPresenter first sends `theme`, the UI theme's name (`violet`, `dark` or `orange`), to every device, and again when it changes. The pages are the same files whatever the theme: the web remote has all three and shows the one it is told, remembering it so it opens in it next time.
- Then `options`: whether Controllers are allowed, new devices may pair, and a password is needed. It sends them again when they change, until the device signs in. The web remote shows Controller only when allowed, but the server enforces every rule itself.
- `pairing` with the device's name: OpenPresenter lists it with the code under Remote Controller until it pairs or leaves. The device sends it again as the name is typed, and the list follows. OpenPresenter can stop a pairing (`refused` with `pairing_stopped`).
- `pair` with the name and the password (when required): the answer is `paired` with a secret, 32 random bytes as hex. A wrong password waits a second, and the fifth closes the connection. A required password that was never set lets nobody pair.
- `sign_in` with that secret and the device's name: `signed_in`, while Controllers are allowed and the device is still paired, whether or not new devices are.
- Then `rename` when the name changes, and what a Controller does: `next`, `previous`, `run_macro` (pinned ones only), `prop` (on or off), `timer` (running or not) and `reset_timer`, by the library's ids. Each says what it wants rather than what to toggle, so sending one twice does no harm. Black and clear were taken out: they aren't on the remote.
- After `signed_in` (or `paired`) OpenPresenter sends what a Controller shows: `slides` (whether Previous and Next go anywhere), `macros` (the pinned ones), `props`, `timers`, and each prop's `picture`. Then only a part that changed is sent again, and to keep traffic low:
  - Running timers are sent once, with the time left; the device counts down by itself. A timer is sent again only when it starts, stops, resets or changes, so a device can be a fraction of a second off.
  - Prop pictures are 320 × 180 JPEGs in base64, made once on the server's threads for every device, and sent once each; a prop is drawn again only when it changes, and remotes see changes half a second after edits stop.
  - Nothing is gathered until a Controller first signs in.
- Next with nothing live goes to the first slide; slides turned off are skipped. With no slides, or none to go to, the button is grayed out.
- Devices name themselves; OpenPresenter only shows the name. Leaving the Controller is closing the connection: the web remote's logo goes home and connects again, and tapping Controller signs in again. A device stays paired until it is removed in OpenPresenter.
- Turning Controllers off or removing a device sends `refused` with a reason and closes the connection.
- Device names are what the device guesses about itself ("iPhone · Safari") until it is given one in the web remote's navbar, 20 characters at most (counted as people see them, an emoji as one). Both ends clean them alike: no control characters, none that show nothing or turn text backward (which could disguise a name), single spaces. Names are only ever shown as text, never read as markup. Devices are known by their secret, not their address: phones change MAC addresses for privacy, and the server only sees IP addresses.

**The operator keeps the devices** in the library's `remote_devices` table (0004): name, secret (`key`), when it paired and when it was last seen. The server keeps the secrets and names in memory, and tells the operator what happens through events.

**Settings → Connections** is one page to scroll through: Displays, Networking and Remote Controller, with a sidebar link to each.

- **Networking** has the switch and the port: 8543 until another from 1024 to 65535 is typed. While listening it reminds that the firewall must allow the port. The port can't change while listening. The switch is remembered: left on, the next launch starts the server again, on a thread of its own after the window is up. A port in use turns the switch off and says so.
- **Remote Controller** has "Allow Controller", "Allow new devices", "Require password for new devices" (grayed out while new devices aren't allowed) and the password, shown as typed only while required. The devices box lists devices pairing now first, with a green "PAIRING: XXX-XXX" and a trash icon that stops the pairing, then the paired ones, "Connected" (in the theme's accent color, blue by default) or "Disconnected" (red), with a trash icon to remove. Names change as the devices change them.
- Everything on this page starts off, except Check for updates on launch.

## Why not

- **A remote hosted on the internet:** browsers block it from reaching the local network (above).
- **Flask or another separate web server:** another program to install and start, with no way to send commands but the protocol socket.
- **A thread per connection (tungstenite alone):** fine for a few remotes, but not for video later.
- **MAC addresses:** a browser can't read them, and phones change them.
- **A key per device instead of a password channel:** browsers on plain HTTP can't use `crypto.subtle`, and a secret sent in the clear could be copied; the channel protects both the password and the secret.
- **A limit on wrong passwords across all connections:** each connection still waits and closes after five; where guessing is a worry, turning off Allow new devices once every remote is paired stops it completely.
- **HTTPS with a certificate:** a computer on a church network has no name a certificate could be issued for, and a self-signed one makes every browser warn.

## Watch out

- The channel hides everything from someone who only listens. Someone who can change traffic could still change the page's own script on its way over plain HTTP; only HTTPS would stop that. Churches on a shared network should keep new devices off once their remotes are paired.
- A device's storage belongs to the address it opened, so a new IP address or port means pairing again. Safari clears storage for sites not visited in 7 days, except Home Screen web apps, and a Home Screen web app has storage apart from Safari's.
- Some systems ask the first time OpenPresenter listens (the macOS and Windows firewalls).
