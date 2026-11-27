# 0086 — Separate Apple Silicon and Intel apps

- **Status:** Accepted (changes ADR-0084)
- **Date:** 2026-11-27
- **Phase:** 12

## Context

ADR-0084 made one universal macOS app holding the code for both Apple Silicon and Intel Macs. Built, it was 213 MB installed and a 94 MB download, because both programs and every bundled GStreamer library carry two copies of their code. The owner prefers two separate apps.

## Decision

- `packaging/macos/build-app.sh VERSION` builds two apps, each in its own disk image: `OpenPresenter-<version>-macOS-AppleSilicon.dmg` and `OpenPresenter-<version>-macOS-Intel.dmg`. Adding `apple-silicon` or `intel` builds only one.
- Each app has the programs for its kind of Mac only. The bundled GStreamer is cut down to that kind too (`lipo -thin`), since the official GStreamer for macOS comes only as a universal framework.
- Both apps keep the same name, bundle identifier and layout, so camera, microphone and screen-recording permissions carry over if someone switches from one to the other.

## Alternatives considered

- **Keeping the universal app:** one download that works on every Mac, but twice the size.
- **Offering both:** three macOS downloads to build, sign and explain.

## Consequences

- Test builds measured 108 MB installed (51 MB download) for Apple Silicon and 114 MB (56 MB) for Intel.
- People have to pick the right download. The release notes and download names say which is which; an Apple Silicon Mac can also run the Intel app through Rosetta, more slowly.
- A release has four files instead of three, and two of them to sign and notarize.
