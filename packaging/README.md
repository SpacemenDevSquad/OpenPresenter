# Packaging

How to build the installers. Why it is done this way is in ADR-0017.

| System | Download | Script |
|---|---|---|
| macOS 11+ (Apple Silicon) | `OpenPresenter-<version>-macOS-AppleSilicon.dmg` | `macos/build-app.sh` |
| macOS 10.15+ (Intel) | `OpenPresenter-<version>-macOS-Intel.dmg` | `macos/build-app.sh` |
| Windows 10+ (64-bit) | `OpenPresenter-<version>-Windows-Setup.exe` | `windows/build-installer.ps1` |
| Linux (x86_64) | `OpenPresenter-<version>-Linux-x86_64.AppImage` | `linux/build-appimage.sh`, or `linux/build-in-docker.sh` anywhere |

They land in `dist/`, which isn't committed. The version given to a script, such as `1.2.0` or `1.2.0-beta.1`, is the one the app reports; `Cargo.toml` stays as it is.

**When the code uses a new GStreamer element**, add its plugin to `gstreamer-plugins.txt`, or the installed app won't have it. `gst-inspect-1.0 <element>` names the plugin.

## Files

| File | Job |
|---|---|
| `gstreamer-plugins.txt` | The GStreamer plugins each system's app bundles. |
| `bundle_gstreamer.py` | Copies those plugins and what they link to into the macOS and Linux apps. |
| `make-update.py` | Signs a release's installers and writes the update file (ADR-0018). |
| `file-icons/` | The icons of OpenPresenter's file types (ADR-0019): the design (`.svg`) and what each system uses (`.icns`, `.ico`, 48 and 256 pixel `.png`), and the app's icon for Windows and Linux (`app.ico`, `app-256.png`). |
| `macos/` | The Mac app's `Info.plist`, entitlements and icon, and the disk image's layout. |
| `windows/` | The Inno Setup script. |
| `linux/` | The AppImage's desktop entry, file types and GStreamer hook. |

## macOS

On macOS 14 or later, either kind of Mac. Once:

1. `xcode-select --install`
2. Python 3.11 or newer, from [python.org](https://www.python.org/downloads/macos/) or `brew install python`
3. `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
4. `brew install pkgconf librsvg`

Then `packaging/macos/build-app.sh 1.2.0`, or add `apple-silicon` or `intel` for one app. The first run downloads the official GStreamer (about 1 GB) and dmgbuild into `~/Library/Caches/OpenPresenter`. Homebrew's GStreamer can't be bundled.

Unsigned, the app opens on another Mac only through **System Settings → Privacy & Security → Open Anyway**. To sign and notarize, set `MACOS_SIGNING_IDENTITY` (the Developer ID Application certificate's name) and `NOTARY_PROFILE` (a `notarytool store-credentials` profile).

- **Never change the bundle identifier**, `com.spacemendevsquad.openpresenter`. macOS remembers permissions by it.
- The disk image's icon places are in both `macos/dmg/dmg-settings.py` and `background.svg`. Change them together.
- The app icon is an Icon Composer icon, `macos/AppIcon.icon`. `macos/make-app-icon.sh` (Xcode 26 or later) compiles it into `macos/app-icon/`, which is committed.

## Windows

On 64-bit Windows 10 or 11:

1. Rust with the MSVC toolchain (Visual Studio Build Tools, "Desktop development with C++").
2. The official **GStreamer**, MSVC 64-bit: the **runtime** and **development** installers, both **Complete**.
3. [Python 3](https://www.python.org), [Inno Setup 6](https://jrsoftware.org/isinfo.php) and pkg-config (`choco install pkgconfiglite`).
4. In PowerShell:

   ```powershell
   $gst = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
   $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig"
   $env:PATH = "$gst\bin;$env:PATH"
   pwsh packaging\windows\build-installer.ps1 -Version 1.2.0
   ```

The installer isn't signed, so Windows may warn (**More info → Run anyway**).

## Linux

With [Docker](https://www.docker.com), from any computer: `packaging/linux/build-in-docker.sh 1.2.0`. On an Apple Silicon Mac the first build takes about an hour; Docker Desktop's **Use Rosetta** setting helps.

Or on 64-bit Ubuntu 22.04 (the AppImage runs on that and newer), with Rust installed:

```sh
sudo apt-get install libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
    gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x librsvg2-bin curl
packaging/linux/build-appimage.sh 1.2.0
```
