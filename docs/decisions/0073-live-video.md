# 0073 — Live Video: a camera or capture card on a slide

- **Status:** Accepted; changed by ADR-0076 (Live Input)
- **Date:** 2026-11-26
- **Phase:** 11 (step 10)

## Context

The owner wants to show a live video feed (a camera, or a capture card bringing in a camera or a computer) on the outputs. The owner chose:
- **A slide element:** a Live Video element that can go on slides, props and screens and be sized, moved and layered like a video.
- **Sound with a volume:** the feed's sound can play, with a volume like a video's.
- **A placeholder in the operator:** only the outputs show the live picture.
- **Nothing when the camera is missing:** no message for the audience.

## Decision

- **Model:** `Element::LiveVideo(LiveVideoBox)`, with the camera and the sound input each an optional `InputDevice` (the system's id, and the name to show while it isn't plugged in), a volume in percent (50 as it comes in), and the background, outline, corners, class and hidden flag every element has. On macOS a capture card's sound is a separate sound input, so the camera and sound are chosen separately. For Hide slide content (ADR-0072) it counts as a video.
- **Choosing devices:** the `media` crate lists cameras (`Video/Source`) and sound inputs (`Audio/Source`) with GStreamer's device monitor, on a background thread, each time a Live Video element is selected. The editor's **LIVE VIDEO** section has Camera and Sound menus (None first; a chosen device that isn't plugged in stays, marked "Not Connected") and a Volume slider when a sound is chosen. A new element takes the first camera listed. Device ids come from the same `device_id` as sound devices, which now also reads macOS cameras' `avf.unique_id`.
- **Operator:** `slide-render` draws a placeholder: a gray box, a camera symbol and the camera's name ("No Camera" until one is chosen). The operator never opens the camera.
- **Output:** a Live Video element is a moving piece (ADR-0053), like a video. Its player (`apps/output/src/live.rs`) finds the devices, runs and stops its GStreamer pipelines **on a thread of its own**, because finding a device takes up to about 150 ms and the window thread must never wait. The camera goes through `videoconvert` and `videoscale` to an app sink at the size shown, without syncing to the clock (live: each picture as soon as it comes). The sound goes through a `volume` element to Audio Output (ADR-0046) in a separate pipeline, so a failing sound input doesn't stop the picture. The same camera and sound input carry on across slides; a volume change applies at once. A camera that isn't plugged in leaves its texture empty, so only the element's background and outline show.
- **Versions:** `.opp`/`.opd`/`.oplib` **format 22**, **protocol 29**. The library database stores slides as JSON, so it needs no schema change.

## Alternatives considered

- **Full screen only** (a macro block putting a feed over everything): simpler, but the owner wants it placed and layered like any element.
- **A live picture in the operator too:** useful, but it would open the camera in two processes and cost CPU on old machines. The owner chose a placeholder.
- **A message when the camera is missing,** as for a missing video file: the owner chose to show the audience nothing.
- **The camera's sound from the same device:** GStreamer's macOS camera source gives pictures only, so the sound input is chosen on its own.

## Consequences

- macOS asks for camera (and microphone) permission the first time the output engine opens one. Run from a terminal, the terminal app is asked. The packaged app (Phase 12) needs `NSCameraUsageDescription` and `NSMicrophoneUsageDescription` in its `Info.plist`.
- The `media` crate now lists cameras and sound inputs too (an addition to ADR-0037's exception in CLAUDE.md Rule 3); it never opens them.
- Rotation, corners, brightness and other video settings beyond volume are left for later if the owner asks.
