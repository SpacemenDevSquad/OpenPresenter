# 0047 — Settings in two categories; noticing sound devices coming back

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9
- **Builds on:** ADR-0046 (Settings → Audio)

## Context

The owner found that when the chosen Audio Output device was unplugged and plugged back in (an AirPlay TV), OpenPresenter didn't use it again until it was chosen once more in Settings. GStreamer's device monitor doesn't report every device coming back; on macOS it doesn't for AirPlay.

The owner also asked for Settings in two categories:
- **Configuration** holds every setting except displays, as **one page to scroll through**. Its sections stay in the sidebar as **jump points** to their part of the page.
- **Connections** holds **Displays**.

## Decision

- **Sound devices:** while the chosen device is missing, or a video is playing (when a device going away matters), the output engine's device thread lists the devices again **every 2 seconds**, on top of what GStreamer reports. When the chosen device comes back (or goes), a playing video's sound moves at once, as when it is chosen. While nothing plays and the device is there, the thread only waits, so an idle output does no work.
- **Settings sidebar:** **Configuration** with its sections underneath (Library, Deck, Video, Audio, Debug), then **Connections** with Displays. A section name opens Configuration scrolled to that section, as far as the page can scroll. Configuration opens first.

## Alternatives considered

- **Listing the devices every few seconds all the time** — it finds every change, but does work while the output is idle; only needed while a device is missing or a video plays.
- **A page per section** (as before) — the owner wants to scroll through all settings.

## Consequences

- Up to 2 seconds after a device comes back before its sound returns.
- Listing devices (40 to 150 ms on a background thread) runs every 2 seconds only while a video plays with a chosen device, or while that device is missing.
