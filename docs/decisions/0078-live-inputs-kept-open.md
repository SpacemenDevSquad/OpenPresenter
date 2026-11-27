# 0078 — Live inputs are kept open while the playlist uses them

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 10)

## Context

A camera opened only when its slide went live, and took about a second to give its first picture, so the rest of the slide appeared first and the camera after it. The owner wants a live input in the playlist to be requested all the time, so it appears with the slide.

## Decision

- The output engine keeps **one open player for every camera and display** that an enabled slide of the playlist, or a screen, uses (not hidden). It is made at the largest size that source is shown at on the open outputs (the whole picture, for a cropped one), and opens again if it is ever shown larger. Sources no longer used are closed. The set is checked when the playlist or screens change and when outputs or displays change (about once a second).
- Off screen, a kept-open player's pictures stop at a **valve** right after the camera: the camera keeps running, but nothing is scaled, converted, copied or drawn, and the window thread isn't woken. Showing it opens the valve, so its next picture (within one camera frame, about 33 ms) is on screen. Hiding forgets the last picture, so an old one never shows.
- A slide's live pieces take their pictures from these players; two elements with the same source share one.
- Live **sound** inputs still open when their slide goes live: a sound input kept playing would be heard.

## Alternatives considered

- **Opening a camera when its slide is next or nearby:** less always-on, but the delay comes back on a jump, and the owner asked for constant input.
- **Scaling and converting pictures off screen too:** instant as well, but costs CPU for nothing on old computers.

## Consequences

- While the playlist uses a camera, its light stays on, and macOS shows it in use.
- A camera plugged in after the playlist was loaded is opened once the playlist or screens change again.
