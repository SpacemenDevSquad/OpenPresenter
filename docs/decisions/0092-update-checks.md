# 0092 — Update checks, signed by the developer

- **Status:** Accepted; downloading and installing are ADR-0094; GitHub signs releases after the owner's approval since ADR-0097
- **Date:** 2026-11-27
- **Phase:** 12 (moved from Future by the owner)

## Context

The owner wants OpenPresenter to update itself, without people downloading each version by hand. CLAUDE.md allows no network calls unless the user turns a network feature on, and no telemetry. The repository stays private for now, so GitHub can't serve update information; the owner has openpresenter.org. An updater is a way into every church's computer, so whatever it installs must be provably the developer's.

## Decision

- **Off until turned on:** Settings → Configuration → Updates has **Check for updates** (off by default) and **Check Now**. With the switch on, a check runs a minute after startup if the last one was a day or more ago, never at startup itself. It shows only in Settings for now: what was found, and **Release Notes**.
- **What is fetched:** `https://openpresenter.org/updates/latest.json` and its minisign signature, `latest.json.minisig`. Nothing about the user or the computer is sent; the user agent is just "OpenPresenter". HTTPS only.
- **Signed by the developer:** the app carries the developer's minisign public key (`crates/updates/update-key.pub`) and believes `latest.json` only if its signature matches. Each download listed in it carries its own minisign signature, checked as the file is read (`updates::verify_download`). So a taken-over website or a changed file can't push anything. The secret key stays with the owner. Until the owner adds the public key, a build says updates aren't set up.
- **`latest.json`:** `version`, `notes` (a web page), and `downloads` by system (`macos-aarch64`, `macos-x86_64`, `windows-x86_64`, `linux-x86_64`), each with `url`, `size` and `signature`. Versions compare as semantic versions (a pre-release comes before its release). `packaging/make-update.py` makes and signs it for a release.
- **New dependencies** (approved by the owner): **ureq** 3 (MIT/Apache-2.0), a small blocking HTTPS client, built with rustls and ring and **the computer's own trusted certificates** (rustls-platform-verifier), which also work behind filtering proxies with their own certificates; **minisign-verify** 0.3 (MIT), signature checks with no dependencies. `cargo deny` now checks only the systems OpenPresenter is built for, since the certificate crates bring in a certificate list (CDLA-Permissive-2.0) only on WebAssembly.
- **Next, one system at a time:** download to a cache folder in the background and check its signature; then **Install and Restart**, offered only when nothing is live: on Windows, the new installer run quietly; on Linux, the AppImage replaced; on macOS, a small helper that swaps the app once OpenPresenter has quit and reopens it.

## Alternatives considered

- **Sparkle (macOS) and WinSparkle:** mature, but a framework per system in Objective-C or C, and a third way for Linux.
- **An updater crate such as cargo-packager-updater or self_update:** they decide the installer formats and flows; ours (a `.dmg` per Mac, an Inno Setup `.exe`, an AppImage) are already set, and the install step is small per system.
- **SHA-256 checksums in `latest.json` instead of signatures:** a checksum only proves a file matches a list; whoever can change the list can change both. The signature is what makes it the developer's.
- **The bundled certificate list (webpki-roots):** a new license to approve, and it fails behind proxies that use their own certificates.

## Consequences

- The operator is about 1.7 MB bigger (33.7 MB → 35.3 MB, release build on macOS).
- **The secret key is precious:** if it is lost, installed copies can never accept another update, and people must download a new version by hand once. If it leaks, an attacker who also controls the website could ship updates. Keep it, and its password, backed up and private.
- Each release adds a step: run `make-update.py`, upload the installers, then `latest.json` and its signature.
