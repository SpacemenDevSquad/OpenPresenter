# 0039 — Videos play while they convert; a setting to turn conversion off

- **Status:** Accepted (a live video now keeps playing its copy until its slide leaves the screen: ADR-0040)
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0037, ADR-0038 (replaces how ADR-0038 names and finds videos)

## Context

The owner described how adding a video should go:
1. The video is **copied into a temporary folder**. A **task converts it to H.264 MP4** in the background, and the progress bar shows that task. Metadata is removed while converting.
2. Meanwhile, if its slide is **live**, OpenPresenter **plays the copy from the temporary folder**. If it can't (an unusual format, or a computer that can't play it), **a message shows instead, saying to wait for the video to finish converting**.
3. When the conversion is done, the **temporary copy is deleted**, and the slide plays the **converted video**.
4. **Settings → Video** has a **"Convert videos" switch, on by default**. Off, an added video is **copied into the media folder as it is**. If the computer can't play such a video, a similar message **says to turn video conversion on**.

## Decision

- **A video's name is the fingerprint of the file it was added from, and never changes.** Slides keep pointing at it while it converts, so no slide is rewritten when it is done. Adding the same file again finds it straight away.
  - This replaces ADR-0038's naming by the stored file plus a `source` column. That column is now simply the same as the name.
- **The database records each video's file and state** (**schema 15**, `media.state`):
  - **converting:** `converting/<name>.<ext>`, the copy waiting in the media folder's `converting` folder;
  - **converted:** `<name>.mp4`;
  - **original:** `<name>.<ext>`, kept as added because conversion is off;
  - **unconvertible:** `<name>.<ext>`, kept as added because converting failed.
- **Adding** (`media::add_video`):
  - The file is read and named, then copied into `converting/`, or straight into the media folder when conversion is off.
  - The video goes on its slide right away. Each file gets its own short background thread.
  - The output engine plays the copy if the slide is live.
- **Converting** (`media::convert_video`, ADR-0038's pipelines) runs **one at a time**, with the progress bar.
  - When done, the row gets `<name>.mp4` and "converted". The waiting copy is deleted, along with the `converting` folder once it is empty.
  - The operator sends **`Command::MediaChanged`** (**protocol 13**). The output engine then draws its slides again and plays the converted file.
  - If converting fails, the copy is kept as **unconvertible** and the user is told.
  - A video removed while it converted has its converted file deleted, so nothing is orphaned.
  - Videos still converting when OpenPresenter quit carry on once it next connects to the output engine.
- **When a video can't play** (GStreamer can't start it, or reports an error), the output engine stops it and draws a **message in the video's place**, at the video's size. The wording depends on the state:
  - **converting:** "This video is still converting. It will play here once it's ready."
  - **original:** "This computer can't play this video. Turn on video conversion in Settings → Video to play it."
  - **unconvertible:** "This video couldn't be converted or played on this computer."
  - **converted:** "This video can't be played."
  - A missing file still shows the placeholder (ADR-0037).
- **Settings → Video → "Convert videos to H.264 MP4 (recommended)"**, on by default (setting `video.convert`). It applies to videos added from then on.

## Consequences

- Database schema 15, protocol 13.
- A video shows on screen the moment it is added, if the computer can play its original format.
- Turning conversion off saves time, but videos in formats the computer can't play show a message.
