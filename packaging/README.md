# Packaging and releases

How OpenPresenter is packaged for people to download (ADR-0084), and how to publish a release.

| System | Download | Made by |
|---|---|---|
| macOS 11+ (Apple Silicon and Intel) | `OpenPresenter-<version>-macOS.dmg` | `macos/build-app.sh` |
| Windows 10+ (64-bit) | `OpenPresenter-<version>-Windows-Setup.exe` | `windows/build-installer.ps1` |
| Linux (x86_64) | `OpenPresenter-<version>-Linux-x86_64.AppImage` | `linux/build-appimage.sh` |

Each one carries both programs, the fonts (with their licenses), and **only the GStreamer plugins OpenPresenter uses**, listed in `gstreamer-plugins.txt`, with the libraries they need. When the code starts using a new GStreamer element, add its plugin to that list, or the installed app won't have it.

## Publishing a release

GitHub Actions does the building (`.github/workflows/release.yml`). On your computer:

```sh
git checkout main && git pull
git tag v0.12.0-beta.1          # or v1.0.0 for a public release
git push origin v0.12.0-beta.1
```

The **Release** workflow then builds the three downloads, on GitHub's own Macs, Windows and Linux machines, in about 20–30 minutes. When it finishes, a release with that name appears under **Releases** on the repository's page, with the three files attached and notes listing the pull requests merged since the last release. Edit the release on GitHub to add your own notes.

- A tag with a `-` in it (`v0.12.0-beta.1`, `v1.0.0-rc.1`) is published as a **pre-release**: GitHub labels it as one and doesn't show it as the latest release.
- A tag without one (`v1.0.0`) is a normal release.
- If a build fails, nothing is published. Fix it, delete the tag (`git tag -d v… && git push origin :refs/tags/v…`) and push it again.

**To try a build without releasing:** on GitHub, open **Actions → Release → Run workflow**, type a version (for example `0.12.0-test`) and run it. The downloads are kept with that run (at the bottom of its page, under **Artifacts**) for 90 days.

## Signing the macOS app

Without signing, macOS warns that the app is from an unidentified developer, and people have to right-click it → **Open** the first time. With your Apple Developer account, the workflow signs and notarizes it, so it opens normally. Add these as **repository secrets** (Settings → Secrets and variables → Actions → New repository secret):

| Secret | What it is |
|---|---|
| `MACOS_CERTIFICATE` | Your **Developer ID Application** certificate and its private key, exported from Keychain Access as a `.p12` file, then base64-encoded: `base64 -i certificate.p12 \| pbcopy`, and paste. |
| `MACOS_CERTIFICATE_PASSWORD` | The password you chose when exporting the `.p12`. |
| `MACOS_SIGNING_IDENTITY` | The certificate's full name, such as `Developer ID Application: Your Name (ABCDE12345)` (`security find-identity -v -p codesigning` lists it). |
| `APPLE_ID` | The Apple ID email of your developer account. |
| `APPLE_APP_PASSWORD` | An **app-specific password** for that Apple ID, made at account.apple.com → Sign-In and Security → App-Specific Passwords. Not your Apple ID password. |
| `APPLE_TEAM_ID` | Your team ID: the 10 characters in brackets in the identity above, also shown at developer.apple.com → Account → Membership. |

To make the certificate if you don't have one: developer.apple.com → Certificates → **+** → **Developer ID Application**, follow the steps, download it and double-click it to add it to your keychain. Then in Keychain Access, find it under **My Certificates**, right-click → **Export**, and save it as a `.p12`.

The bundle identifier is `com.spacemendevsquad.openpresenter` (`macos/Info.plist`). Don't change it after release: macOS remembers camera, microphone and screen-recording permissions by it.

The Windows installer and the Linux AppImage aren't signed. Windows may show a SmartScreen warning ("Windows protected your PC" → More info → Run anyway) until the installer has been downloaded enough, or is signed with a code-signing certificate.

## Building on your own computer

The scripts need what the workflow installs first (see the top of each script): the official GStreamer (on macOS the **universal framework packages** from gstreamer.freedesktop.org, not Homebrew's), plus a few tools. Then, from the repository's folder:

```sh
packaging/macos/build-app.sh 0.12.0-test                         # macOS
pwsh packaging\windows\build-installer.ps1 -Version 0.12.0-test  # Windows
packaging/linux/build-appimage.sh 0.12.0-test                    # Linux
```

The files land in `dist/` (not committed).
