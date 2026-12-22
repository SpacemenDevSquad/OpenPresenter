# 0012 — Sound

- **Status:** Accepted

## Decision

**Sounds on slides** (walk-in music, effects) are an element shown as a fixed-size icon that only the operator sees. A sound plays while its slide is live, carries on if the next slide has it too, and has the same Playback window as videos.

- Converted to **AAC in `.m4a`** in the same queue as videos: about 1 MB a minute, against 10 for WAV.
- Files are in the media folder's `sounds` folder, and sounds **travel like pictures** (0009), inside `.opp`, `.opd` and `.oplib` files. Like pictures and videos, they **stay until purged** in Settings → Media, which keeps those a library deck, prop, theme or screen uses and those the operator has open.

**Settings → Audio** chooses two devices: **Audio Output** for slides, and **Audio Monitoring** for the Playback window.

- A chosen device that isn't plugged in plays **nothing**, so sound never comes out of the wrong speakers.
- When a device changes or comes back, a playing video restarts from where it was on the new one. The sink isn't swapped inside a running pipeline, whose clock comes from it.
- Each has a volume that only makes things quieter (100% is normal). It multiplies with each element's own.

## Why not

- **Sounds that play on across slides:** the owner chose to stop with the slide.
- **Falling back to the default device:** the owner chose silence.

## Watch out

- Devices coming and going are watched through GStreamer's device providers, started directly: stopping a device monitor while its own thread starts them could free memory twice (a crash on Linux with no sound server). They don't report every device coming back (AirPlay on macOS), so devices are listed again every 2 seconds, but only while one is missing or a video plays.
- Listing devices takes 40 to 150 ms: never on the window thread.
