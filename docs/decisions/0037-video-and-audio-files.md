# 0037 — Video and audio: H.264 MP4, a media folder, GStreamer in both apps

- **Status:** Accepted (videos are no longer removed automatically; the user purges the video folder: ADR-0040)
- **Date:** 2026-11-24
- **Phase:** 9
- **Builds on:** ADR-0023 (pictures)

## Context

The owner wants video and audio handled "the same way as images" (ADR-0023): converted to one good format, without metadata, kept once and removed when nothing uses them. The questions were which format, and where to keep files that can be gigabytes.

The owner decided:
- **H.264** is the standard. OpenPresenter **converts videos to H.264 automatically**, with **the computer's own encoder** (VideoToolbox, Media Foundation, VA-API), as was done for HEIC pictures. Nothing like x264 is bundled.
- **4K is supported.** A computer too old to play a 4K video can have it converted with HandBrake or similar before adding it.
- Conversion runs **in the background**, with **a small progress bar in the top corner**, so the user can keep working.
- **File → Export → "Export playlist with videos"** bundles the videos into the playlist file when the user asks for it.
- A video that **can't be found** shows **a placeholder**.
- **GStreamer** is used for playback, and also in the operator (converting, first frames). The app should stay **under 100 MB installed** in version 1, and GStreamer's bundled parts fit in that.

## Decision

### Format

- **Video:** H.264 video with AAC sound, in MP4.
  - Most church media already is H.264 in MP4 or MOV.
  - Every computer of the last decade decodes H.264 in hardware, so playback stays smooth on the reference hardware.
  - WebM (VP9 or AV1) would be 30–50% smaller, but most 2015-era computers can't decode those in hardware, so they would play on the processor and drop frames. That can be revisited when AV1 decoding is common on old machines.
- **Videos already in H.264** (MP4 or MOV) are kept as they are, rewritten into MP4 without metadata such as GPS and camera details. That is fast and loses no quality. Others (ProRes, AVI, WMV, HEVC…) are converted once with the computer's own H.264 encoder. Up to 4K, either way round, is kept.
- **Audio** (details later in this phase): MP3, AAC and Opus are kept, without tags or album art. WAV, AIFF and FLAC are converted to Opus, transparent at about 160 kbps and about a tenth of the size.

### Where files live

- **A `media` folder next to the database**, holding each file once, named by its fingerprint like pictures, with its kind's extension.
  - Unlike pictures, videos are **not stored in the database**: SQLite handles very large blobs poorly, and GStreamer plays from a file.
  - The database records each file and which decks and designs use it. Files nothing uses are deleted, as pictures are (no orphans).
- **Playlist, deck and library files refer to videos by fingerprint.** Saving stays fast, even with autosaving.
  - **Export playlist with videos** writes a self-contained copy. The file container (ADR-0006) was designed to hold media as-is.
  - Opening a file whose videos are missing shows the placeholder, and says which videos are needed.

### Software

- **GStreamer** (`gstreamer-rs`, MIT/Apache; GStreamer itself LGPL):
  - **The output engine** plays. GStreamer decodes in hardware and sends the sound to the default output for now; choosing a device comes later.
  - **The operator**, through the `media` crate, reads a video's size and length, makes first-frame thumbnails and converts, always on background threads.
  - This is an exception to the rule that only the output engine uses GStreamer. Playback never happens in the operator.
- **Development:** `brew install gstreamer` on macOS. It is about 1 GB, because Homebrew adds every plugin and 110 libraries (GTK, ffmpeg, Python…). None of that ships.
- **The app** (Phase 12) bundles only what is used: core, GLib, the MP4 reader, the computer's decoders and encoders, and sound output. That is estimated at 30–50 MB on macOS and Windows; Linux uses the system's GStreamer. Together with today's ~45 MB, this stays under the **100 MB budget**, which is checked at packaging time.

### Drawing a slide with a video

- A **video element** sits on a slide like a picture.
- **The output engine** draws such a slide as two images: the elements **under** the video, and the elements **over** it (lyrics over a motion background, on transparency).
  - Each decoded frame is placed between them on the graphics card, into the slide's image, so crossfades work as before.
  - One decoder serves every display showing the slide. There is one sound.
- **Everywhere else** (the editor, thumbnails, the operator's preview), and on the output when the file is missing, the video is drawn as a **placeholder**.

## Alternatives considered

- **Each computer's own video system** (AVFoundation, Media Foundation; GStreamer only on Linux): nearly 0 MB added, but three implementations to write and test. The owner chose GStreamer, within the 100 MB goal.
- **Videos inside the database or always inside playlist files:** large blobs, and multi-gigabyte saves on every autosave.
- **Converting everything to WebM:** see Format.

## Consequences

- Developers need GStreamer installed (see the README), and CI installs it on every OS.
- Playlist files without "with videos" need the media folder of the computer they were made on.
- Converting, the progress bar, the export, audio-only items and choosing the sound device come in later steps of Phase 9.
