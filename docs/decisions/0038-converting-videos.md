# 0038 — Converting videos in the background, and the output status

- **Status:** Accepted (how videos are named and found again is replaced by ADR-0039: a video keeps the name of the file it was added from)
- **Date:** 2026-11-24
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0037

## Context

ADR-0037 decided that videos are stored as H.264 MP4, converted automatically with the computer's own encoder. The owner asked for:
- **A little progress bar** at the top right, next to the output's status, while videos convert. When hovered, it shows details such as "Progress 20%, 1 of 2 videos". The user keeps working meanwhile.
- **"Output disconnected" with a blue dot** when the output engine is running but shows on no display.

## Decision

- **Storing** (`media::import_video`):
  - A video that already is H.264, with AAC sound or none, and fits 4K is only **rewritten** into MP4 (`parsebin` → `mp4mux`): fast, with no quality lost.
  - Anything else is **converted** (`decodebin` → shrunk to 4K with even sides → H.264 → `mp4mux`, and sound → AAC).
  - **The computer's own encoders, in this order:**
    - **macOS:** `vtenc_h264_hw`, `vtenc_h264` (VideoToolbox); sound `atenc` (AudioToolbox).
    - **Windows:** `mfh264enc`, `nvh264enc`, `qsvh264enc`, `amfh264enc`; sound `mfaacenc`.
    - **Linux:** `vah264enc`, `vaapih264enc`, `v4l2h264enc`; sound `avenc_aac`, `fdkaacenc`, `voaacenc`.
  - x264 is never used, even where it is installed, because it won't ship. Without an encoder, the user is told to convert the video first, for example with HandBrake.
  - **No metadata:** the MP4 writer keeps only tags set on it (`TagMergeMode::KeepAll`). The only tag set is a fixed creation date, 1 January 2000, so no "now" ends up in the file.
  - **Progress** comes from the position against the length, five times a second.
  - The stored file is written under a temporary name and renamed when complete. It is then named by its fingerprint.
- **Found again by its original file:** hardware encoders don't produce the same bytes twice, so the fingerprint of the stored file can't recognize a video added again.
  - The database now also records the fingerprint of the **original file** (`media.source`, **schema 14**).
  - Adding a file already stored finds it at once, without converting it again.
- **The queue** (`controller/videos.rs`):
  - Videos are converted **one at a time** on a background thread, using their own database connection to find videos already stored.
  - Each goes onto **the slide it was added to**, even if another slide of the same deck or design is shown by then.
  - If that deck isn't open in the editor any more, a message says it wasn't placed.
- **The progress bar:** a thin bar left of the output's status, showing the current video's progress. Hovering shows "Converting *name* / Progress: 20% / Converted: 1 of 2 videos". It is hidden when nothing converts.
- **The output status:**
  - **Green dot, "Output connected":** the output shows on at least one display.
  - **Blue dot, "Output disconnected":** the output engine runs, but shows on none.
  - Starting, reconnecting and problems are as before.

## Consequences

- Database schema 14.
- Converting a long video takes a while, but the user keeps working.
- Not yet: cancelling a conversion, and conversion on Windows and Linux, which isn't tried because only macOS is available here.
