# 0018 — Updates, signed by the developer

- **Status:** Accepted

## Decision

**Off until turned on.** Settings → Maintenance → Updates checks openpresenter.org at most once a day, a minute after startup, or on **Check Now**. Nothing about the user or the computer is sent.

**Pre-releases only when asked for.** **Include pre-releases** is off by default. The website has an address for each: `/updates/latest.json` names the newest full version, `/updates/pre-release/latest.json` the newest of any kind. The app also refuses a pre-release (a version with a dash) itself while the switch is off, whatever the website answers. Turning it off forgets a pre-release already downloaded. Someone on a pre-release is offered the full version when it is out, either way.

**Only the developer's key counts.** An updater is a way into every church's computer, so the app carries a minisign public key (`crates/updates/update-key.pub`) and believes `latest.json` only if its signature matches. Each installer has its own signature, checked as it downloads. Taking over the website is not enough to push an update.

**Two ways to install:**

- **Update Found** offers **Update Now** (download, quit, install, reopen), **Release Notes** and **Ignore** (until the next start). It can be canceled while it downloads, not once it installs.
- **Automatically install updates** (off by default) downloads quietly and installs **when OpenPresenter quits**, never during a service. The next start says so.

**Installing.** The new version is prepared while the app runs; a small helper swaps it in after it quits, putting the old one back if that fails.

| System | How |
|---|---|
| macOS | The app copied out of the `.dmg`; it must pass `codesign` and have the same developer team |
| Linux | The new AppImage in place of the old |
| Windows | The setup `.exe`, run silently |

**Dependencies:** `ureq` with rustls and the computer's own certificates (so it works behind filtering proxies), and `minisign-verify`.

## Why not

- **Sparkle, WinSparkle:** a framework per system, and a third way for Linux.
- **Checksums instead of signatures:** whoever can change the file can change the list.
- **Installing as soon as nothing is live:** quitting can never surprise a service.

## Watch out

- **The secret key is precious.** Lost, and installed copies can never update again. Leaked, and someone who also has the website can ship updates. It is with the owner, and in GitHub's protected `release` environment (0017).
- minisign 2 makes a newer kind of key by default, which the app can't read; `-E` makes the right kind. `make-update.py` checks.
- Installing has been tried on macOS; Windows and Linux still need trying.
