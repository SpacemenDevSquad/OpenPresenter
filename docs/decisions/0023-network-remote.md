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
- Then `rename` when the name changes, and what a Controller does: `next` and `previous` with the `playlist` and `slide` it saw live, `go_to` with a `playlist` and the `slide` chosen in it, `run_macro` (pinned ones only), `prop` (on or off), `timer` (running or not) and `reset_timer`, by the library's ids. Each says what it wants rather than what to toggle, so sending one twice does no harm: Previous and Next do nothing once another slide is live, and `go_to` does nothing unless its playlist is the offered one and the open playlist is unchanged since, since edits renumber slides. Black and clear were taken out: they aren't on the remote.
- After `signed_in` (or `paired`) OpenPresenter sends what a Controller shows: `slides` (whether Previous and Next go anywhere), `live` (the playlist's id and the live slide's number in running order, either `null`), `macros` (the pinned ones), `props`, `timers`, and each prop's `picture`. Then only a part that changed is sent again, and to keep traffic low:
  - Running timers are sent once, with the time left; the device counts down by itself. A timer is sent again only when it starts, stops, resets or changes, so a device can be a fraction of a second off.
  - Prop pictures are 320 × 180 JPEGs in base64, made once on the server's threads for every device, and sent once each; a prop is drawn again only when it changes, and remotes see changes half a second after edits stop.
  - Nothing is gathered until a Controller first signs in.
- **The live slide is drawn on the device** by OpenPresenter's own renderer: `slide-render` built as WebAssembly with wasm-bindgen, by the crate in the web remote's repository (`wasm/`), which uses `model` and `slide-render` from here. After the controls OpenPresenter sends `playlist`, the open playlist offered as pieces: its id (a hash of everything in it), its file's name (shown while it downloads), the data fingerprint, the CCLI license number, the size of its own data, and `items`, each piece's name and size: `image/<id>` and `poster/<media id>` (a `postcard` `StoredImage`) and `font/<hash>` (a font file: the bundled families it uses, Noto Sans always, and fonts that came in files; fonts that came with the system can't be passed on). `null` when nothing is open, with `unsaved` true when the playlist has never been saved. The device asks `fetch` with names (`playlist` for its own data); each piece comes sealed on its own, as a zero byte, the name's length in two bytes, the name, and the bytes, so pictures aren't base64. A piece no longer offered gets `missing`. Only offered pieces can be asked for, not any picture in the library.
  - Remotes get the playlist as it was opened or last saved (Save, Save As or autosave), never unsaved edits: a remote mid-edit would show half-made slides. An autosave without changes sends nothing. A playlist never saved shows "Please save the playlist on OpenPresenter to view the slides.", and so does a live slide past the remote's last one. It is gathered on a thread of its own; pieces are read from the library only when asked for, and pictures' sizes are measured once.
  - Sent ahead and kept on the device, the service itself sends only `live`. The web remote keeps pieces in IndexedDB by name, refuses a playlist over 500 MB, and drops the least recently used past 900 MB, under what `navigator.storage.estimate()` allows. Browsers allow more (about 60% of the disk in Chrome and Safari 17, 1 GB before Safari asks in older Safari), but a remote must never fill a phone; videos will be sent later.
  - `postcard` stores no field names, so the renderer reads only data from the same types: `model::DATA_FINGERPRINT`, a hash of the model crate's code without comments, is offered, and the remote draws only when its renderer's matches ("Update OpenPresenter or the Web Remote"). The web remote's release builds the renderer from OpenPresenter's `main`, so **every OpenPresenter release has a web remote release beside it**.
  - The renderer holds every font but only the pictures of the slides around the live one, so a phone never holds a playlist's. The browser decodes photos, far faster than WebAssembly, shrunk to the size slides are drawn at, and hands them over with `slide-render`'s `give_picture`. It needs Safari 16.4, Chrome 96 and Firefox 105; older browsers keep the buttons, and older phones are left to a native app.
  - A tapped Previous or Next shows the change only once `live` says so; meanwhile "Going to the next slide" or "Going back a slide", kept through a dropped connection and asked again from the slide it saw. One waits at a time; the other button replaces it.
- Next with nothing live goes to the first slide; slides turned off are skipped. With no slides, or none to go to, the button is grayed out.
- Devices name themselves; OpenPresenter only shows the name. Leaving the Controller is closing the connection: the web remote's logo goes home and connects again, and tapping Controller signs in again. A device stays paired until it is removed in OpenPresenter.
- Turning Controllers off or removing a device sends `refused` with a reason and closes the connection.
- Device names are what the device guesses about itself ("iPhone · Safari") until it is given one in the web remote's navbar, 20 characters at most (counted as people see them, an emoji as one). Both ends clean them alike: no control characters, none that show nothing or turn text backward (which could disguise a name), single spaces. Names are only ever shown as text, never read as markup. Devices are known by their secret, not their address: phones change MAC addresses for privacy, and the server only sees IP addresses.

**The operator keeps the devices** in the library's `remote_devices` table (0004): name, secret (`key`), when it paired and when it was last seen. The server keeps the secrets and names in memory, and tells the operator what happens through events.

**Settings → Connections** is one page to scroll through: Displays, Networking and Remote Controller, with a sidebar link to each.

- **Networking** has the switch and the port: 8543 until another from 1024 to 65535 is typed. While listening it reminds that the firewall must allow the port. The port can't change while listening. The switch is remembered: left on, the next launch starts the server again, on a thread of its own after the window is up. A port in use turns the switch off and says so.
- **Web Remote**, under Networking, shows the address as a QR code beside its options while it is hosted (black on white, which every phone's camera reads), and the address after "Listening at" can be selected and copied.
- **Remote Controller** has "Allow Controller", "Allow new devices", "Require password for new devices" (grayed out while new devices aren't allowed) and the password, shown as typed only while required. The devices box lists devices pairing now first, with a green "PAIRING: XXX-XXX" and a trash icon that stops the pairing, then the paired ones, "Connected" (in the theme's accent color, blue by default) or "Disconnected" (red), with a trash icon to remove. Names change as the devices change them.
- Everything on this page starts off, except Check for updates on launch.

## Why not

- **A remote hosted on the internet:** browsers block it from reaching the local network (above).
- **Flask or another separate web server:** another program to install and start, with no way to send commands but the protocol socket.
- **A thread per connection (tungstenite alone):** fine for a few remotes, but not for video later.
- **MAC addresses:** a browser can't read them, and phones change them.
- **A key per device instead of a password channel:** browsers on plain HTTP can't use `crypto.subtle`, and a secret sent in the clear could be copied; the channel protects both the password and the secret.
- **A limit on wrong passwords across all connections:** each connection still waits and closes after five; where guessing is a worry, turning off Allow new devices once every remote is paired stops it completely.
- **Sending pictures of slides instead of the playlist:** every slide change would cost a picture during the service, and a wireless display will need the renderer anyway.
- **JavaScript drawing slides itself:** a second renderer that would never look quite the same.
- **HTTPS with a certificate:** a computer on a church network has no name a certificate could be issued for, and a self-signed one makes every browser warn.

## Watch out

- The channel hides everything from someone who only listens. Someone who can change traffic could still change the page's own script on its way over plain HTTP; only HTTPS would stop that. Churches on a shared network should keep new devices off once their remotes are paired.
- A device's storage belongs to the address it opened, so a new IP address or port means pairing again. Safari clears storage for sites not visited in 7 days, except Home Screen web apps, and a Home Screen web app has storage apart from Safari's.
- Some systems ask the first time OpenPresenter listens (the macOS and Windows firewalls).
