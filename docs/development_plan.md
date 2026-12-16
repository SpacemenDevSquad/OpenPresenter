# Development plan

OpenPresenter is built in small phases. Each is finished, tested and tagged before the next starts, and each is designed with the owner before any code. Nothing from a later phase is built early.

## Current phase: 12 — First real release

**Goal:** a build the church can install and use on Sunday.

**Decided with the owner**

- Signed and notarized macOS apps (Apple Silicon and Intel), a Windows setup program and a Linux AppImage, each with GStreamer inside (ADR-0017).
- GitHub builds releases from a version tag; the owner approves the signing and publishes the draft.
- The database, the files and the protocol start at version 1 (ADR-0004).
- The user guide and first-launch setup are on openpresenter.org, not part of this phase.

**Built:** packaging, app icons, logs and crash files, updates, file icons and double-clicking, Credits, the version 1 formats, and the release workflow.

**Done when**

- [ ] Every row of [`user_testing.md`](user_testing.md) is ticked on every supported system, with the budgets met on the reference hardware and the church's real projector
- [ ] A volunteer installs it and runs a service with no help from the developer
- [x] A release made by the GitHub workflow has all four installers attached (`v0.12.0-alpha.1`)
- [x] The database, files and protocol are at version 1, with nothing left from the pre-releases
- [x] Settings → Credits lists what OpenPresenter is built with
- [x] `packaging/README.md` explains how to build each installer
- [ ] Tagged `v1.0.0`

**Still to try:** file opening and update installing on Windows and Linux; anything at all on macOS 10.15.

## Performance budgets

A change that breaks one is a bug.

| What | Budget |
|---|---|
| Launch to a usable window | Under 1 s |
| Key press to the start of a transition | 1 frame |
| Transitions | Steady 60 fps on the reference hardware |
| Idle CPU and GPU | Near zero |
| Memory, both programs, typical library | Under 300 MB |
| Installed size | Goal: under 100 MB (macOS is at about 110) |

**Reference hardware:** a ~2015 Intel laptop with integrated graphics, 8 GB and Windows 10; a ~2015 Intel Mac with macOS 10.15; and the church's iMac Pro (Intel), the first real deployment.

## Releases and testing

| | Pre-release (end of each phase) | Public release (`v1.0.0` onward) |
|---|---|---|
| CI | Passes on macOS, Windows and Linux | The same |
| By hand | On at least one system, named in the changelog | On every system: macOS Intel and Apple Silicon, Windows, Linux X11 and Wayland |
| Budgets | Measured and noted | Met on the reference hardware |

To close a phase: tick its criteria, update `features.md` and `CHANGELOG.md`, move it to the table below, and tag it.

## Finished phases

All were tried by the owner on macOS (Apple Silicon). Details are in the [changelog](CHANGELOG.md).

| Phase | What it added |
|---|---|
| 0 — Foundation | The repository, CI and license checks |
| 1 — Words on a screen | Lyrics on a projector, with smooth fades |
| 2 — Many displays | Any number of displays, remembered and hot-plugged |
| 3 — Protocol and operator | The operator window, `.opp` files, safe display adding |
| 4 — Library and editor | The deck library and the slide editor |
| 5 — Polish | Slide labels, reordering, the menu bar, a keyboard-only service |
| 6 — ProPresenter import | Songs, libraries and playlists; text styled by the character |
| 7 — Text import | SongSelect lyrics |
| 8 — Looks | Pictures, props, themes, PowerPoint, a view per screen |
| 9 — Media | Video, sound, GIFs, autosave, bundles |
| 10 — Reflow and snapping | Editing text quickly, snapping, rotation, more shapes |
| 11 — Macros | Block macros, timers, hotkeys, live input, cropping |

## After 1.0

Picked one at a time from the **Future** features in [`features.md`](features.md), each as its own phase.
