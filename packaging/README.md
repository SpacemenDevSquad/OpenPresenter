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

Releases are built by hand, on each system, and attached to a GitHub release:

1. Merge the phase into `main` and tag it: `git tag v0.12.0` (or a pre-release such as `v0.12.0-beta.1`), then `git push origin v0.12.0`.
2. Build each installer from that tag, with the version without its `v` (see *Building the installers*).
3. Put the four files in one folder (`dist/` on the Mac) and make the checksums file, which lets people check their download is exactly what you published (README → *Verifying a download*):

   ```sh
   cd dist
   shasum -a 256 OpenPresenter-0.12.0-beta.1-* > SHA256SUMS.txt
   shasum -a 256 -c SHA256SUMS.txt    # each file: OK
   ```

   Make it after signing and notarizing: stapling changes the `.dmg`, and so its checksum.
4. On GitHub, **Releases → Draft a new release**, choose the tag, write the notes (the changelog's entry for that version), attach the four files, `SHA256SUMS.txt`, `latest.json` and `latest.json.minisig`, and tick **Set as a pre-release** for a pre-release. Or from a terminal with the GitHub CLI, in `dist/`:

   ```sh
   gh release create v0.12.0-beta.1 --prerelease --notes-file notes.md \
       OpenPresenter-0.12.0-beta.1-macOS-AppleSilicon.dmg \
       OpenPresenter-0.12.0-beta.1-macOS-Intel.dmg \
       OpenPresenter-0.12.0-beta.1-Windows-Setup.exe \
       OpenPresenter-0.12.0-beta.1-Linux-x86_64.AppImage \
       SHA256SUMS.txt latest.json latest.json.minisig
   ```

   openpresenter.org shows the release within ten minutes: its notes, its downloads, and the update file installed copies check. Make `latest.json` (see *Updates*) before creating the release, after `SHA256SUMS.txt`.

## Updates

Installed copies can check openpresenter.org for a newer version (Settings → Updates, ADR-0092). They only believe update information signed with **your update key**, a minisign key separate from the Apple and Windows certificates.

**Once:** make the key (`brew install minisign` first), choosing a password:

```sh
minisign -G -p crates/updates/update-key.pub -s ~/.minisign/openpresenter-update.key
```

Commit `crates/updates/update-key.pub`: builds made after that check updates with it. **Back up the secret key file and its password** somewhere safe and private (a password manager). Lost, installed copies can never accept another update; leaked, someone who also took over the website could ship one.

**Each release**, after building, signing and notarizing, in `dist/`:

```sh
../packaging/make-update.py 1.2.0 https://openpresenter.org/releases/1.2.0 \
    https://openpresenter.org/download/1.2.0 OpenPresenter-1.2.0-*
```

It signs each installer and writes `latest.json` and `latest.json.minisig` (minisign asks for the password each time). Attach both to the GitHub release with the installers (see *Publishing a release*). openpresenter.org reads them from the newest release and serves them at `https://openpresenter.org/updates/`, and the installers at `https://openpresenter.org/download/<version>/` (the website repository's README explains how). Installed copies see the new version at their next check.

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
