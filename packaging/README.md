# Packaging and releases

The scripts that make the installers people download (ADR-0084, ADR-0085). How to run them is in the main [README](../README.md#building-the-installers); this page has the details.

| System | Download | Made by |
|---|---|---|
| macOS 11+ (Apple Silicon) | `OpenPresenter-<version>-macOS-AppleSilicon.dmg` | `macos/build-app.sh` |
| macOS 10.15+ (Intel) | `OpenPresenter-<version>-macOS-Intel.dmg` | `macos/build-app.sh` |
| Windows 10+ (64-bit) | `OpenPresenter-<version>-Windows-Setup.exe` | `windows/build-installer.ps1` |
| Linux (x86_64) | `OpenPresenter-<version>-Linux-x86_64.AppImage` | `linux/build-appimage.sh` (or `linux/build-in-docker.sh` from any computer with Docker) |

Each one carries both programs, the fonts (with their licenses), and **only the GStreamer plugins OpenPresenter uses**, listed in `gstreamer-plugins.txt`, with the libraries they need (`bundle_gstreamer.py` on macOS and Windows, linuxdeploy on Linux). When the code starts using a new GStreamer element, add its plugin to that list, or the installed app won't have it (`gst-inspect-1.0 <element>` says which plugin it is in). The files land in `dist/`, which isn't committed.

On macOS, `build-app.sh` uses the official GStreamer framework if it is installed in `/Library/Frameworks`. If not, it downloads the official runtime and development packages (universal: each app keeps only its own half) (version `GSTREAMER_VERSION`, default 1.26.10) and unpacks them into `~/Library/Caches/OpenPresenter/gstreamer-<version>`, without installing anything; later builds reuse them. Homebrew's GStreamer can't be used: it is built for one kind of Mac only and expects to live in `/opt/homebrew`.

The macOS disk image has its own icon and a background showing where to drag the app (ADR-0087): `macos/dmg/volume-icon.svg`, `macos/dmg/background.svg`, and the window layout in `macos/dmg/dmg-settings.py` (read by dmgbuild). The icons' places are in both of the last two, so change them together.

## Publishing a release

Releases are built by hand, on each system, and attached to a GitHub release:

1. Merge the phase into `main` and tag it: `git tag v0.12.0` (or a pre-release such as `v0.12.0-beta.1`), then `git push origin v0.12.0`.
2. Build each installer from that tag, with the version without its `v` (see the README).
3. On GitHub, **Releases → Draft a new release**, choose the tag, write the notes (the changelog's entry for that version), attach the four files, and tick **Set as a pre-release** for a pre-release. Or from a terminal with the GitHub CLI:

   ```sh
   gh release create v0.12.0-beta.1 --prerelease --notes-file notes.md \
       dist/OpenPresenter-0.12.0-beta.1-macOS-AppleSilicon.dmg \
       dist/OpenPresenter-0.12.0-beta.1-macOS-Intel.dmg \
       OpenPresenter-0.12.0-beta.1-Windows-Setup.exe \
       OpenPresenter-0.12.0-beta.1-Linux-x86_64.AppImage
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
