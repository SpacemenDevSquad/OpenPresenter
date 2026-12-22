# 0011 — Videos

- **Status:** Accepted

## Decision

### Format and storage

- **H.264 with AAC in MP4**, up to 4K: every computer of the last decade decodes it in hardware. Files already in H.264 are only rewritten, without metadata. Others are converted with **the computer's own encoder** (VideoToolbox, Media Foundation, VA-API…). x264 is never used, since it doesn't ship. Settings can set a smaller maximum, or turn conversion off.
- Videos live in the **`videos` folder** of the `media` folder beside the database, named by the fingerprint of the file they were **added** from. That name never changes, so slides needn't be rewritten when converting ends. (Hardware encoders don't make the same bytes twice, so the result can't be the name.)
- **Videos are never deleted on their own:** a saved playlist may refer to one. Settings → Media shows the folder's size, opens it and can purge it. A purge keeps the videos a library deck, prop, theme or screen uses and those the operator has open.

### Adding

The video goes on its slide at once and plays from a copy while it converts in the background, one at a time (the encoder is the limit: two at once were no faster). **A live video is never switched to its converted file**; that waits until its slide leaves the screen. After a crash, half-written files are cleared and waiting videos convert again.

### Playing

- **GStreamer** plays in the output engine only. A slide is split around its **moving elements** (videos, GIFs, live inputs) into still images and layers, and the GPU puts them together, so lyrics sit over a motion background and crossfades work as usual. One player serves every display.
- There is no limit on videos per slide. Pictures are made at the size shown, and frames are batched. On an M1 Pro at 4K, 25 videos took about 1.3 cores and 790 MB and stayed smooth.
- A video that can't play shows why, in a gray box in its place: still converting, conversion is off, or "Video File Missing".
- **The video decoder** is Auto (GStreamer's best-ranked, usually the hardware's), Hardware (VideoToolbox, Direct3D 11 or VA-API) or Software, in Settings → Media. The output engine ranks the other kind out (GStreamer marks hardware decoders "Hardware" in their class), so playbin can't pick one: a video the chosen kind can't decode shows a message naming the setting, rather than falling back. Ranks are the program's, so a change takes effect from the next video. The operator's previews and conversions keep Auto.
- **Frames go to the GPU as the decoder makes them** (NV12 or I420), and a small shader turns them into RGB, with the video's own color matrix (BT.601, BT.709 or BT.2020) and range. Nothing is converted on the processor, and half the bytes are copied. For 10 s of 1080p H.264 on an M1 Pro, this took the processor from 2.3 s to 0.6 s (VP9, decoded in software: 4.5 s to 3.0 s). Live inputs and GIFs still arrive as RGBA.
- Brightness is a multiply in the shader: 50% is as recorded.

### The Playback window

Start, end, skipped parts, Loop and volume (50% as recorded, 100% twice as loud) are settings on the element; the file isn't cut. The output plays the parts as GStreamer segments, so skips and loops have no gap. The window previews through the `media` crate.

The editor and thumbnails show a **poster**, the picture 1 second in, stored like any picture.

### During the show

When the live slide has exactly one video or sound (motion backgrounds count), Show has a play/pause button and a bar under the output preview. The output engine owns it: `SetMediaPaused` and `SeekMedia` act on that one player, and `PlaybackChanged` reports where it is four times a second while it plays, and not at all while it is paused or there is none, so a still slide costs nothing. Dragging the bar is live: the operator pauses a playing one on press, sends a `SeekMedia` for each move, and plays it again on release, so no protocol change was needed. The player makes one jump at a time and keeps only the newest waiting one, so a fast drag never queues up; each paused jump shows its picture (the sink's preroll), about 25 ms for 1080p H.264 or VP9 on an M1 Pro. While a jump is under way the player reports where it is going, as GStreamer can't say where it is then. Played again after its end, it starts over.

### In the operator

The `media` crate may use GStreamer to read, convert and preview, always on background threads.

## Why not

- **WebM (VP9, AV1):** smaller, but 2015-era computers can't decode it in hardware.
- **Each system's own video framework:** nothing to bundle, but three implementations.
- **Videos in the database or in every playlist file:** huge records and slow saves.

## Watch out

- Frames are converted to RGBA on the processor. Doing it on the GPU is the next step if older computers struggle.
- Homebrew's GStreamer is for development only; see 0017 for what ships.
