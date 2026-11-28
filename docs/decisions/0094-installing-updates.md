# 0094 — Installing updates

- **Status:** Accepted (changes ADR-0092's "downloading and installing come next")
- **Date:** 2026-11-28
- **Phase:** 12

## Context

ADR-0092 built update checks. The owner tried them with a real release (0.12.0-beta.2): a check found it, but nothing installed it. They want an **Automatically install updates** setting, and, when an update is found otherwise, an **Update Found** pop-up with **Update Now**, **Release Notes** and **Ignore** (which only stops the pop-up for the rest of the session). Installing means OpenPresenter quits and reopens, so the displays go blank for a few seconds.

## Decision

- **Automatically install updates** (Settings → Configuration → Updates, off by default): an update found by any check is downloaded quietly and installed **when OpenPresenter quits**, never during a service. There is no pop-up; the next start says **OpenPresenter Updated** with the new version (and its Release Notes). The owner's choices.
- Otherwise a check that finds an update shows **Update Found**: the new version and this one, **Update Now**, **Release Notes** (opens the page; the pop-up stays) and **Ignore** (no more pop-ups for that version this session; Check Now still shows it). **Update Now** downloads with its progress shown, then quits and reopens straight away, whatever is on the displays (the owner's choice), after the usual question about unsaved changes. If the user keeps working at that question, the update installs at quit instead.
- **Downloading** (`updates::download`): the installer for this system, from the address in the signed `latest.json`, into the cache folder. Its minisign signature (from `latest.json`) is checked as it arrives, and its size must match; anything else is deleted and reported.
- **Preparing** (`updates::install::prepare`), while OpenPresenter runs:
  - **macOS:** the `.dmg` is opened where nothing shows it (`hdiutil -nobrowse`), its app copied beside the installed one as `.OpenPresenter-update.app` (`ditto`), and the image closed. The copy must pass `codesign --verify --deep --strict` and be signed by the same developer team as the installed app.
  - **Linux:** the new AppImage is copied beside the installed one (`$APPIMAGE`) and made runnable.
  - **Windows:** the downloaded setup `.exe` is used as it is.
  
  A copy that wasn't installed from an installer (a developer build) says it can't update itself.
- **Installing** (`updates::install::install_after_exit`), as OpenPresenter quits: a small helper is started on its own and waits for OpenPresenter to end. On macOS and Linux it moves the installed app aside, moves the new one into its place (putting the old one back if that fails) and deletes the old one. On Windows it runs the installer with `/VERYSILENT` (it installs where the last one did, asking Windows for permission if needed). Then, for Update Now, it starts the new version.
- **After an update**, the first start clears the downloaded files and shows the notice. The last version that ran is kept in the settings (`updates.last_version`) to know.

## Alternatives considered

- **Installing automatically right away when nothing is live:** the owner chose quit, which can never surprise a service.
- **A pop-up even with automatic installs:** the owner chose quiet installs with a notice afterwards.
- **Sparkle / WinSparkle / AppImageUpdate:** see ADR-0092; the steps per system are small, and signatures are already ours.

## Consequences

- Tested on macOS with the real 0.12.0-beta.2 release: found, downloaded (33 MB, 2 s) and signature-checked, unpacked, `codesign`-verified with the same team; the helper's swap is tested on files. Windows and Linux installing is compiled and linted for those systems but not yet run there.
- On macOS the app must be in a folder the user can write to (as `/Applications` is for administrators); otherwise preparing says so, and the user can download from openpresenter.org.
- A forced quit or crash with an update ready doesn't install it; the next check downloads it again.
