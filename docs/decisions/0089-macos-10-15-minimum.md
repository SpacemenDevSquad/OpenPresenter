# 0089 — macOS 10.15 is the oldest supported

- **Status:** Accepted (changes ADR-0001)
- **Date:** 2026-11-27
- **Phase:** 12

## Context

ADR-0001 set macOS 11 Big Sur as the oldest macOS. The owner wants OpenPresenter to run on macOS 10.15 Catalina too, so older Intel Macs still found in churches can use it.

## Decision

- The **Intel app** is built for **macOS 10.15** (`MACOSX_DEPLOYMENT_TARGET` and the app's `LSMinimumSystemVersion`). The **Apple Silicon app** stays at **macOS 11**, since every Apple Silicon Mac came with 11 or later.
- Checked before the change: the newest macOS call OpenPresenter makes (`NSScreen.localizedName`, for display names) arrived in 10.15; the official GStreamer 1.26 libraries need 10.13 (one needs 10.15); wgpu, winit and Slint support older versions than 10.15.

## Alternatives considered

- **Keeping macOS 11:** simpler testing, but leaves out Macs that can't update past Catalina (many from 2012 to 2013).
- **Going lower than 10.15:** the display names and the `ULMO` disk images (ADR-0088) need 10.15.

## Consequences

- The reference "potato" Mac in `development_plan.md` now runs 10.15, the oldest supported.
- Nothing has been run on 10.15 yet; testing a release on a Catalina Mac is the way to find anything missed (Rule: say which platform was tested).
- New macOS code must not use anything newer than 10.15 without a fallback.
