# 0087 — How the macOS disk image looks

- **Status:** Accepted; dmgbuild 2.0.0 and smaller disk images since ADR-0088
- **Date:** 2026-11-27
- **Phase:** 12

## Context

The macOS disk images (ADR-0086) opened as a plain white Finder window with the generic disk icon. The owner wants them styled like other apps' disk images (Firefox's was the example): a disk icon of its own, and a background showing where to drag the app.

## Decision

- **Disk icon** (`packaging/macos/dmg/volume-icon.svg`): an external drive in the macOS 26 style, solid violet (`#8B5CF6`, the logo's) with a glassy shine and a frosted band along the bottom, and the logo's white screen and stand on it.
- **Background** (`packaging/macos/dmg/background.svg`, 720 × 440 points, rendered for normal and Retina screens): the logo's blue-to-violet gradient with soft light and waves, a white rounded box around each icon, and a white arrow from the app to Applications. Finder draws the icons' names in black, so each name sits on a white pill, as in Firefox's.
- **dmgbuild** 1.6.7 (MIT, Python) lays out the window: size, hidden toolbar and sidebar, icon size and places, background and disk icon (`packaging/macos/dmg/dmg-settings.py`). `build-app.sh` installs it into its own Python environment in `~/Library/Caches/OpenPresenter` the first time, as it does for GStreamer. It is a build tool, not part of the app, so it isn't in Credits (ADR-0083).
- The app's `.app` ending isn't hidden through dmgbuild: that marks the app with Finder data, which `codesign` rejects ("detritus not allowed"). Finder hides it anyway.

## Alternatives considered

- **create-dmg:** drives Finder with AppleScript, so a Finder window opens and moves on screen during every build.
- **Writing the window layout by hand** (Finder's `.DS_Store` format): undocumented; dmgbuild already does it.
- **The version 2.0.0 of dmgbuild:** released eleven days earlier; 1.6.7 has been out since January.

## Consequences

- Building a macOS disk image needs Python 3 and, the first time, internet access to install dmgbuild.
- Changing an icon's place means changing both `dmg-settings.py` and `background.svg`.
- If Finder ever draws the names in white (for example in dark mode), the pills will need another look.
