# 0088 — dmgbuild 2 and LZMA disk images

- **Status:** Accepted (changes ADR-0087)
- **Date:** 2026-11-27
- **Phase:** 12

## Context

ADR-0087 used dmgbuild 1.6.7, which makes disk images with `hdiutil`. macOS 27 deprecates `hdiutil` (the build printed warnings), and dmgbuild 2.0.0, released on 2026-11-16, uses `diskutil` instead. It also offers newer compression formats. A test with the Apple Silicon app: 43.7 MB with the old format (`UDZO`), 43.3 MB with `ULFO`, 32.0 MB with `ULMO` (LZMA).

## Decision

- `build-app.sh` installs **dmgbuild 2.0.0** (the owner chose it now rather than waiting until it was two weeks old).
- The disk images use **`ULMO`**: the smallest download. It opens on macOS 10.15 and later, which is OpenPresenter's oldest (ADR-0089).
- Building the macOS disk images needs **macOS 14 or later**, as dmgbuild 2 does. People installing the app don't.

## Alternatives considered

- **Staying on 1.6.7:** works until Apple removes `hdiutil`, with bigger downloads.
- **`ULFO`** (dmgbuild's new default): opens on older macOS, barely smaller than before.

## Consequences

- Downloads are about a quarter smaller: 32.1 MB (Apple Silicon) and 37.5 MB (Intel) in the test builds.
- dmgbuild 2.0.0 was new; if it misbehaves, setting `DMGBUILD_VERSION=1.6.7` and the format back to `UDZO` returns to ADR-0087's setup.
