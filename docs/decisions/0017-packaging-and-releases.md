# 0017 — Packaging and releases

- **Status:** Accepted

How to do it is in `packaging/README.md`; this is why it is done that way.

## Decision

| System | Package |
|---|---|
| macOS | Signed and notarized `.dmg`: one for Apple Silicon (macOS 11+), one for Intel (10.15+) |
| Windows 10+ | Setup `.exe`, made with Inno Setup |
| Linux (x86_64) | AppImage, built on Ubuntu 22.04 |

**Only the GStreamer we use is bundled:** the plugins in `packaging/gstreamer-plugins.txt` and what they link to. At startup a small helper adds the bundled plugin folder, if the program is installed. The apps are about 110 MB installed on macOS; all of GStreamer would be several hundred.

**Two Mac apps, not one universal app,** which was twice the size (213 MB).

**macOS 10.15 is the oldest,** for older Intel Macs still in churches. `NSScreen.localizedName` and the LZMA disk images need it, so it can't go lower.

**The disk image** is laid out by `dmgbuild` 2, in the `ULMO` format: a quarter smaller than the usual one.

**The version comes from the build.** The scripts set `OPENPRESENTER_VERSION`, so the tag, the installer's name and what the app reports always match. `Cargo.toml`'s version is only for developer builds. Pre-releases are written `beta.1`, with the dot, so `beta.10` sorts after `beta.9`.

**The app icon** on macOS is an Icon Composer icon, `packaging/macos/AppIcon.icon`: the logo's gradient as the bottom layer and its screen above it. Xcode's `actool` compiles it into `Assets.car` (named by `CFBundleIconName`) and an `.icns` for systems before macOS 11; both are committed, so release machines needn't have Xcode 26. macOS 26 and later draw it in the system's own shape, light, dark or tinted; macOS 11 to 15 show actool's renders, on Apple's grid. (A hand-drawn `.icns` either looked too big on macOS 11 to 15, or was put in a gray square by macOS 26.) The gradient is a layer, not the icon's fill, because Icon Composer draws fills top to bottom only. The app icon on Windows is put inside both programs by `winresource`, at build time. Windows on every system set it through Slint.

**Uninstalling is OpenPresenter's own job,** from Settings → Maintenance, because a Mac app or an AppImage has no uninstaller and deleting it leaves the library behind. It asks whether to keep the library, settings and logs, quits, and leaves a small helper (a shell script, or PowerShell on Windows) to wait for both programs to end, delete, and on Windows run the installer's own uninstaller. Only files OpenPresenter made are removed: a library in a chosen folder takes only its own files, and the folder only if nothing else is left. Backups in a chosen folder are kept.

**GitHub builds releases** from a `v*` tag (`.github/workflows/release.yml`), with the same scripts as by hand.

- Secrets are in two environments usable only from `main` and `v*` tags: `macos-signing`, and `release`, which **the owner must approve for each run**.
- The result is a **draft**. Nothing is public until the owner publishes it.
- Only GitHub's own actions run near the keys, with no restored cache. A tag without the Apple certificate fails rather than making an unsigned release.

**CI runs on pull requests, and on `main` after each merge,** but not for changes to documentation alone. Only the run on `main` saves compiled dependencies, because pull requests can reuse `main`'s but not each other's. Releases never use them.

## Why not

- **Universal Mac app, MSI, Flatpak, `.deb`:** size, or the owner's choice.
- **`create-dmg`:** opens and moves Finder windows during the build.
- **Signing with no approval:** anyone able to push a tag could ship an update.

## Watch out

- **Using a new GStreamer element means adding its plugin to the list,** or the installed app won't have it while developer builds work.
- Homebrew's GStreamer can't be bundled: it is for one kind of Mac and expects its own folder.
- Setting environment variables at startup is `unsafe` in Rust 2024, hence the helper.
- `codesign` rejects an app with Finder data on it, and folders with a dot in the name.
- The Windows and Linux installers are unsigned for now.
- If CI becomes a required check, documentation-only pull requests will wait forever.
