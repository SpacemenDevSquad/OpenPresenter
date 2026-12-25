# Packaging and releases

How to make the installers people download, and publish them. Why it is done this way is in ADR-0017 and ADR-0018.

| System | Download | Script |
|---|---|---|
| macOS 11+ (Apple Silicon) | `OpenPresenter-<version>-macOS-AppleSilicon.dmg` | `macos/build-app.sh` |
| macOS 10.15+ (Intel) | `OpenPresenter-<version>-macOS-Intel.dmg` | `macos/build-app.sh` |
| Windows 10+ (64-bit) | `OpenPresenter-<version>-Windows-Setup.exe` | `windows/build-installer.ps1` |
| Linux (x86_64) | `OpenPresenter-<version>-Linux-x86_64.AppImage` | `linux/build-appimage.sh`, or `linux/build-in-docker.sh` anywhere |

They land in `dist/`, which isn't committed.

**When the code uses a new GStreamer element**, add its plugin to `gstreamer-plugins.txt`, or the installed app won't have it. `gst-inspect-1.0 <element>` names the plugin.

## Versions

Replace `1.2.0` below with the version: `1.2.0`, or `1.2.0-beta.1` for a pre-release (with the dot, so `beta.10` sorts after `beta.9`).

- The version given to the scripts is the one the app reports. Use the same one for every system and the tag. `Cargo.toml` stays as it is.
- **Never reuse a version**, even for a test. Caches may keep the old file under the same name.
- Pre-releases are opt-in: the download page shows them after ticking **Show pre-releases**, and the app finds them only with **Include pre-releases** on. The dash in the version is what makes the app treat it as one, so a pre-release always needs it.

## Releasing on GitHub

1. **Name it in the changelog.** In `docs/CHANGELOG.md`, move what is under **Unreleased** to a new `## [1.2.0] — date — title` heading below it, written exactly as the version. The draft's notes are that section; without one, they are a template to fill in.
2. **Tag it.** Merge into `main`, then `git tag v1.2.0` and `git push origin v1.2.0`.
3. **Wait** for the four builds on the **Actions** tab.
4. **Approve the signing:** open the run, then **Review deployments → release → Approve and deploy**. Only approve a run you started.
5. **Try the draft's installers**, check the notes, and **Publish release**. Nothing is public before that.
6. **Check it.** Within ten minutes, [the download page](https://openpresenter.org/download) and [`latest.json`](https://openpresenter.org/updates/latest.json) show the new version, and an older copy finds it with **Check Now**. For a pre-release, tick the boxes above; its file is [`pre-release/latest.json`](https://openpresenter.org/updates/pre-release/latest.json).

7. **Release the Web Remote the same day** ([OpenPresenter-Remote-Web](https://github.com/SpacemenDevSquad/OpenPresenter-Remote-Web), its `docs/releases.md`). Its release builds the slide renderer from `main`, and remotes draw slides only with a renderer from the same data types, so every OpenPresenter release has one beside it.

To only try the installers, use **Actions → Release → Run workflow**. No release is made.

**Set up once**, under **Settings → Environments**, each limited to the branch `main` and tags `v*`:

| Environment | Secrets |
|---|---|
| `macos-signing` | `MACOS_CERTIFICATE` (the Developer ID certificate with its key, as a `.p12` in base64), `MACOS_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_APP_PASSWORD`, `APPLE_TEAM_ID` |
| `release`, with you as a **required reviewer** | `UPDATE_KEY` (the whole text of the secret key file), `UPDATE_KEY_PASSWORD` |

## Releasing by hand

1. **Tag it**, as above.
2. **Build** each installer from that tag, on its own system (below), and put all four in `dist/` on the Mac. Finish signing first: it changes the files.
3. **Make the checksums.** The second command should say `OK` for each:

   ```sh
   cd dist
   shasum -a 256 OpenPresenter-1.2.0-* > SHA256SUMS.txt
   shasum -a 256 -c SHA256SUMS.txt
   ```
4. **Make the update file**, still in `dist/`. minisign asks for the key's password five times:

   ```sh
   ../packaging/make-update.py 1.2.0 https://openpresenter.org/releases/1.2.0 \
       https://openpresenter.org/download/1.2.0 OpenPresenter-1.2.0-*
   ```
5. **Publish** (add `--prerelease` for a pre-release):

   ```sh
   gh release create v1.2.0 --notes-file notes.md OpenPresenter-1.2.0-* \
       SHA256SUMS.txt latest.json latest.json.minisig
   ```
6. **Check it**, as above.

## Updates and their key

Installed copies fetch `latest.json` from openpresenter.org. It names the newest version, its notes, and each system's download with its size and signature. The app believes it, and each download, only if your **update key** signed them. The public half is in the app (`crates/updates/update-key.pub`).

`make-update.py VERSION NOTES_URL DOWNLOAD_URL FILE…` signs each installer, recognized by the end of its name, then writes and signs `latest.json`. It checks every signature against the app's public key before it finishes. The key is read from `~/.minisign/openpresenter-update.key`, or wherever `OPENPRESENTER_UPDATE_KEY` says.

The key was made with `minisign -G -E`. Without `-E`, minisign 2 makes a kind the app can't read. Keep the secret file and its password backed up and private:

- **Lost:** installed copies can never update again. Make a new key, replace `update-key.pub` and release; everyone has to download that version by hand.
- **Leaked:** do the same, straight away. Someone who also controls the website or the repository could ship an "update".

## Building for macOS

On macOS 14 or later, either kind of Mac. Once:

1. `xcode-select --install`
2. Python 3.11 or newer, from [python.org](https://www.python.org/downloads/macos/) or `brew install python`
3. `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
4. `brew install pkgconf librsvg`

Then run `packaging/macos/build-app.sh 1.2.0`, or add `apple-silicon` or `intel` for one app. The first run downloads the official GStreamer (about 1 GB) and dmgbuild into `~/Library/Caches/OpenPresenter`. Homebrew's GStreamer can't be bundled.

### Signing and notarizing

Without this, the app is signed only for the Mac that built it. On another, it opens through **System Settings → Privacy & Security → Open Anyway**.

Once, on the Mac you build on:

1. **The certificate:** on developer.apple.com, **Certificates → + → Developer ID Application**. Download it and double-click it. `security find-identity -v -p codesigning` shows its full name.
2. **An app-specific password:** account.apple.com → **Sign-In and Security**.
3. **Save the details** in the keychain (the team ID is the 10 characters in brackets in the name):

   ```sh
   xcrun notarytool store-credentials openpresenter-notary \
       --apple-id you@example.com --team-id ABCDE12345 --password <app-specific password>
   ```

Then each build, which waits a few minutes for Apple:

```sh
MACOS_SIGNING_IDENTITY="Developer ID Application: Your Name (ABCDE12345)" \
NOTARY_PROFILE=openpresenter-notary \
packaging/macos/build-app.sh 1.2.0
```

### Good to know

- **Never change the bundle identifier**, `com.spacemendevsquad.openpresenter`. macOS remembers permissions by it.
- The disk image's icon places are in both `macos/dmg/dmg-settings.py` and `background.svg`. Change them together.
- The Mac app icon is made in Icon Composer's format, `macos/AppIcon.icon`, and compiled by `macos/make-app-icon.sh` (Xcode 26 or later) into `macos/app-icon/`, which is committed. macOS sizes and shapes it like every other app's icon. Change it with `docs/assets/logo.svg`, run the script, and commit what it writes.
- File icons for every system are made on a Mac by `file-icons/make-file-icons.py`. To change them, edit the script, run it, and commit what it writes.

## Building for Windows

On 64-bit Windows 10 or 11:

1. Install Rust with the MSVC toolchain (Visual Studio Build Tools, "Desktop development with C++").
2. Install the official **GStreamer**, MSVC 64-bit: the **runtime** and the **development** installer, both **Complete**.
3. Install [Python 3](https://www.python.org), [Inno Setup 6](https://jrsoftware.org/isinfo.php) and pkg-config (`choco install pkgconfiglite`).
4. In PowerShell, with the folder GStreamer was installed in:

   ```powershell
   $gst = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
   $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig"
   $env:PATH = "$gst\bin;$env:PATH"
   pwsh packaging\windows\build-installer.ps1 -Version 1.2.0
   ```

**Signing:** the script doesn't sign yet, so Windows may warn until the installer has been downloaded enough (**More info → Run anyway**). With a code-signing certificate, sign it by hand before making the checksums:

```powershell
signtool sign /fd sha256 /tr http://timestamp.digicert.com /td sha256 /a OpenPresenter-1.2.0-Windows-Setup.exe
signtool verify /pa OpenPresenter-1.2.0-Windows-Setup.exe
```

## Building for Linux

With [Docker](https://www.docker.com), from any computer: `packaging/linux/build-in-docker.sh 1.2.0`. On an Apple Silicon Mac the first build takes about an hour; Docker Desktop's **Use Rosetta** setting helps.

Or on 64-bit Ubuntu 22.04 (the AppImage runs on that and newer), with Rust installed:

```sh
sudo apt-get install libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
    gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x librsvg2-bin curl
packaging/linux/build-appimage.sh 1.2.0
```

AppImages aren't signed: people check them with `SHA256SUMS.txt`, and the app checks updates with the update key.
