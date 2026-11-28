# Packaging and releases

The scripts that make the installers people download (ADR-0084, ADR-0085), and how to run them.

| System | Download | Made by |
|---|---|---|
| macOS 11+ (Apple Silicon) | `OpenPresenter-<version>-macOS-AppleSilicon.dmg` | `macos/build-app.sh` |
| macOS 10.15+ (Intel) | `OpenPresenter-<version>-macOS-Intel.dmg` | `macos/build-app.sh` |
| Windows 10+ (64-bit) | `OpenPresenter-<version>-Windows-Setup.exe` | `windows/build-installer.ps1` |
| Linux (x86_64) | `OpenPresenter-<version>-Linux-x86_64.AppImage` | `linux/build-appimage.sh` (or `linux/build-in-docker.sh` from any computer with Docker) |

Each one carries both programs, the fonts (with their licenses), and **only the GStreamer plugins OpenPresenter uses**, listed in `gstreamer-plugins.txt`, with the libraries they need (`bundle_gstreamer.py` on macOS and Windows, linuxdeploy on Linux). When the code starts using a new GStreamer element, add its plugin to that list, or the installed app won't have it (`gst-inspect-1.0 <element>` says which plugin it is in). The files land in `dist/`, which isn't committed.

## Building the installers

Each system builds its own; the files land in `dist/`. Replace `1.0.0` with the version you are building.

### macOS

Two disk images, one app for each kind of Mac. Build on **macOS 14 or later** (dmgbuild needs it), on either kind of Mac.

1. **Xcode's command-line tools** (`codesign`, `lipo`, `iconutil`, `tiffutil`): `xcode-select --install`.
2. **Python 3.11 or newer**, used by `bundle_gstreamer.py` and dmgbuild. The `python3` that comes with the command-line tools is older; install one from [python.org](https://www.python.org/downloads/macos/) or with `brew install python`.
3. **Rust** with both Mac targets: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
4. **pkgconf and librsvg** (`rsvg-convert` draws the icons and the disk image's background): `brew install pkgconf librsvg`.
5. Run `packaging/macos/build-app.sh 1.0.0` for both apps, or add `apple-silicon` or `intel` for one.

The first run needs the internet: it downloads the official GStreamer for macOS (about 1 GB, see below) and installs dmgbuild 2.0.0 into its own Python environment, both in `~/Library/Caches/OpenPresenter`. Nothing is installed on the Mac itself, and later builds reuse them. The app is signed only locally unless you set up signing (see *Signing the macOS app*).

### Windows

`OpenPresenter-1.0.0-Windows-Setup.exe`, built on 64-bit Windows 10 or 11.

1. Install Rust with the MSVC toolchain (rustup's default on Windows, with Visual Studio Build Tools' "Desktop development with C++").
2. Install the **official GStreamer** for Windows (MSVC 64-bit): both the **runtime** and the **development** installer, choosing **Complete**.
3. Install [Python 3](https://www.python.org), [Inno Setup 6](https://jrsoftware.org/isinfo.php) and pkg-config (for example `choco install pkgconfiglite`).
4. In PowerShell, point the build at GStreamer (adjust the folder if it was installed elsewhere):

   ```powershell
   $gst = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
   $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig"
   $env:PATH = "$gst\bin;$env:PATH"
   ```
5. Run `pwsh packaging\windows\build-installer.ps1 -Version 1.0.0`.

### Linux

`OpenPresenter-1.0.0-Linux-x86_64.AppImage`, built on 64-bit Ubuntu 22.04 (the AppImage runs on that and newer systems; build on the oldest you want to support).

1. Install Rust.
2. Install GStreamer and the tools:

   ```sh
   sudo apt-get install libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
       gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
       gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x librsvg2-bin curl
   ```
3. Run `packaging/linux/build-appimage.sh 1.0.0`.

Or, from any computer with [Docker](https://www.docker.com) (a Mac too), run `packaging/linux/build-in-docker.sh 1.0.0`, which does all of the above in an Ubuntu 22.04 container. On an Apple Silicon Mac it's slow (the first build takes about an hour); turning on Docker Desktop's **Use Rosetta for x86_64/amd64 emulation** helps.

## How the macOS build works

On macOS, `build-app.sh` uses the official GStreamer framework if it is installed in `/Library/Frameworks`. If not, it downloads the official runtime and development packages (universal: each app keeps only its own half) (version `GSTREAMER_VERSION`, default 1.26.10) and unpacks them into `~/Library/Caches/OpenPresenter/gstreamer-<version>`, without installing anything; later builds reuse them. Homebrew's GStreamer can't be used: it is built for one kind of Mac only and expects to live in `/opt/homebrew`.

The macOS disk image has its own icon and a background showing where to drag the app (ADR-0087): `macos/dmg/volume-icon.svg`, `macos/dmg/background.svg`, and the window layout in `macos/dmg/dmg-settings.py` (read by dmgbuild). The icons' places are in both of the last two, so change them together.

## Publishing a release

Releases are built by hand and attached to a GitHub release. openpresenter.org reads them from there: it shows the downloads and release notes, and serves the update file installed copies check. Below, replace `1.2.0` with the version (`1.2.0-beta.1` for a pre-release).

1. **Tag it.** Merge into `main`, then `git tag v1.2.0` and `git push origin v1.2.0`.
2. **Build the installers** from that tag, on each system (see *Building the installers*), signing and notarizing the macOS ones. Put all four in `dist/` on the Mac:

   ```text
   OpenPresenter-1.2.0-macOS-AppleSilicon.dmg
   OpenPresenter-1.2.0-macOS-Intel.dmg
   OpenPresenter-1.2.0-Windows-Setup.exe
   OpenPresenter-1.2.0-Linux-x86_64.AppImage
   ```

   Do the next steps only after this: notarizing changes a `.dmg`, and with it its checksum and signature.
3. **Make the checksums**, which let people check a download is exactly what you published (README → *Verifying a download*):

   ```sh
   cd dist
   shasum -a 256 OpenPresenter-1.2.0-* > SHA256SUMS.txt
   shasum -a 256 -c SHA256SUMS.txt
   ```

   The last command should say `OK` for each installer.
4. **Make the update file**, still in `dist/` (what it does is under *Updates* below):

   ```sh
   ../packaging/make-update.py 1.2.0 https://openpresenter.org/releases/1.2.0 \
       https://openpresenter.org/download/1.2.0 OpenPresenter-1.2.0-*
   ```

   minisign asks for your update key's password five times: once per installer, then once for `latest.json`. You now have `latest.json` and `latest.json.minisig` in `dist/`.
5. **Publish it on GitHub:** **Releases → Draft a new release**, choose the tag, write the notes (the changelog's entry for that version; openpresenter.org shows them), and attach the four installers, `SHA256SUMS.txt`, `latest.json` and `latest.json.minisig`. Tick **Set as a pre-release** for a pre-release. Or, from a terminal in `dist/` with the GitHub CLI:

   ```sh
   gh release create v1.2.0 --notes-file notes.md \
       OpenPresenter-1.2.0-macOS-AppleSilicon.dmg \
       OpenPresenter-1.2.0-macOS-Intel.dmg \
       OpenPresenter-1.2.0-Windows-Setup.exe \
       OpenPresenter-1.2.0-Linux-x86_64.AppImage \
       SHA256SUMS.txt latest.json latest.json.minisig
   ```

   (Add `--prerelease` for a pre-release.)
6. **Check it.** Within ten minutes, `https://openpresenter.org/download` shows the new version, `https://openpresenter.org/updates/latest.json` shows its version number, and an older installed copy finds it with **Settings → Updates → Check Now**.

openpresenter.org offers the newest **full** release; until there is one, the newest pre-release. So once a full release is out, a later pre-release isn't offered to everyone, by the download page or by update checks.

## Updates

**How it works.** An installed copy with **Settings → Updates** turned on (or after **Check Now**) fetches `https://openpresenter.org/updates/latest.json` and `latest.json.minisig`, which the site takes from the newest release on GitHub. `latest.json` gives the newest version, its release notes page, and for each system its download with that file's own signature. The app believes it only if `latest.json.minisig` was made with **your update key**: its public half is built into the app (`crates/updates/update-key.pub`, key ID `C0AD8E6244EA03E1`), and only you hold the secret half. So even someone who took over the website or the GitHub repository couldn't make installed copies accept something you didn't sign. (Downloading and installing updates come later, ADR-0092.)

**Your update key** is a minisign key, separate from the Apple and Windows certificates. It was made once, with `minisign -G -p ~/.minisign/openpresenter-update.pub -s ~/.minisign/openpresenter-update.key` and a random password kept in a password manager. Keep the secret key file (`~/.minisign/openpresenter-update.key`) and its password backed up and private:

- **Lost:** installed copies can never accept another update. Make a new key, put its public half in `crates/updates/update-key.pub`, and release; everyone has to download that release by hand once.
- **Leaked:** someone who also controls the website or the repository could ship an "update". Do the same as above, straight away.

**What `make-update.py` does.** `make-update.py VERSION NOTES_URL DOWNLOAD_URL FILE…`, where:

| | What it is | For 1.2.0 |
|---|---|---|
| `VERSION` | The version, without the `v`, exactly as tagged | `1.2.0` |
| `NOTES_URL` | The page the app's **Release Notes** button opens (openpresenter.org makes it from the release's notes on GitHub) | `https://openpresenter.org/releases/1.2.0` |
| `DOWNLOAD_URL` | Where openpresenter.org serves that release's installers | `https://openpresenter.org/download/1.2.0` |
| `FILE…` | The installers. Each is recognized by the end of its name (`-macOS-AppleSilicon.dmg`, `-macOS-Intel.dmg`, `-Windows-Setup.exe`, `-Linux-x86_64.AppImage`); anything else is skipped | `OpenPresenter-1.2.0-*` |

It signs each installer with your secret key, writes `latest.json` (the version, the notes page, and each installer's address, size and signature), then signs `latest.json` into `latest.json.minisig`. It changes no installer. It finds the key at `~/.minisign/openpresenter-update.key`, or wherever `OPENPRESENTER_UPDATE_KEY` says. The result looks like this:

```json
{
  "version": "1.2.0",
  "notes": "https://openpresenter.org/releases/1.2.0",
  "downloads": {
    "macos-aarch64": {
      "url": "https://openpresenter.org/download/1.2.0/OpenPresenter-1.2.0-macOS-AppleSilicon.dmg",
      "size": 32101234,
      "signature": "untrusted comment: signature from minisign secret key\n…"
    },
    "…": "macos-x86_64, windows-x86_64, linux-x86_64 the same way"
  }
}
```

## Signing the macOS app

Signed and notarized with an Apple Developer account, the app opens normally on any Mac. `build-app.sh` signs with your certificate when `MACOS_SIGNING_IDENTITY` is set, and notarizes when it also has `NOTARY_PROFILE` (or `APPLE_ID`, `APPLE_APP_PASSWORD` and `APPLE_TEAM_ID`).

Without a certificate it signs the app locally, which is fine for trying a build but not for publishing. The app opens on the Mac that built it. On another Mac (downloaded, AirDropped or copied), macOS says it can't verify the app; to open it anyway: **System Settings → Privacy & Security → Open Anyway**, or in Terminal `xattr -dr com.apple.quarantine /Applications/OpenPresenter.app`.

Once, on the Mac you build on:

1. **The certificate.** developer.apple.com → Certificates → **+** → **Developer ID Application**; follow the steps, download it and double-click it so it goes into your keychain. `security find-identity -v -p codesigning` then shows its full name, such as `Developer ID Application: Your Name (ABCDE12345)`.
2. **An app-specific password** for your Apple ID: account.apple.com → Sign-In and Security → App-Specific Passwords.
3. **Save the notarizing details** in the keychain (your team ID is the 10 characters in brackets above):

   ```sh
   xcrun notarytool store-credentials openpresenter-notary \
       --apple-id you@example.com --team-id ABCDE12345 --password <app-specific password>
   ```

Then build with:

```sh
MACOS_SIGNING_IDENTITY="Developer ID Application: Your Name (ABCDE12345)" \
NOTARY_PROFILE=openpresenter-notary \
packaging/macos/build-app.sh 0.12.0
```

Notarizing uploads the `.dmg` to Apple and waits for its check, usually a few minutes.

The bundle identifier is `com.spacemendevsquad.openpresenter` (`macos/Info.plist`). Don't change it after release: macOS remembers camera, microphone and screen-recording permissions by it.

The Windows installer and the AppImage aren't signed. Windows may show a SmartScreen warning ("Windows protected your PC" → More info → Run anyway) until the installer has been downloaded enough, or is signed with a code-signing certificate.

## Where things go

- **macOS:** `OpenPresenter.app/Contents/MacOS/` (both programs, for that kind of Mac only, like everything in the app), `Resources/` (fonts, icon, license), `Frameworks/GStreamer/` (`lib/`, `lib/plugins/` and `libexec/scanner/`, with links named `gstreamer-1.0` to them, since `codesign` rejects a folder with that name).
- **Windows:** under Program Files, `bin\` (both programs, the fonts, GStreamer's DLLs), `lib\gstreamer-1.0\`, `libexec\gstreamer-1.0\`.
- **Linux AppImage:** `usr/bin/`, `usr/share/openpresenter/fonts/`, `usr/lib/gstreamer-1.0/`, `usr/libexec/gstreamer-1.0/`, and the libraries linuxdeploy adds.
